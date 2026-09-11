//! Public buffered evidence read: real retained MCAP and current native owner.
use super::*;
use engram_core::claim::{ClaimScope, PrivacyClass as ClaimPrivacy, ScopeDimensions, ScopeId};
use engram_core::entity::{ScopeValue, SiteId};
use engram_core::proto::HomewalkVerifiedImportRequest;
use engram_hub::claims::ClaimStoreContext;
use engram_hub::homewalk::admission::{
    CapabilityKind, NativeEvidenceSelection, NativeReadCandidates, SourceRole,
};

async fn admitted() -> (Run, IssuedCapability, NativeReadCandidates, Uuid, Uuid) {
    let setup_started = std::time::Instant::now();
    let mut run = prepare(selector()).await;
    let prepared_in = setup_started.elapsed();
    let reconcile_started = std::time::Instant::now();
    let wire = run.reconcile().await.unwrap();
    let decoded = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(
        decoded.phase,
        HomewalkImportPhase::ReviewPending as i32,
        "native evidence fixture admission: prepared in {prepared_in:?}, reconciled in {:?}; receipt={decoded:?}",
        reconcile_started.elapsed()
    );
    let receipt = receipt(&wire, HomewalkImportPhase::ReviewPending);
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let request = HomewalkVerifiedImportRequest::decode(run.wire.as_slice()).unwrap();
    let event =
        Uuid::from_slice(&request.import_request.unwrap().source_evidence[0].event_id).unwrap();
    let context = fixture::context(&run.all);
    let subject = fixture::id(&run.all["source_actors"]["model"]);
    let grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_secs(120),
        )
        .await
        .unwrap();
    let scope = ClaimScope::new(
        SiteId::from_bytes(context.site_id().into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(context.tenant_id().into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(context.purpose()).unwrap(),
        None,
        vec![],
        ClaimPrivacy::SensitivePersonal,
    )
    .unwrap();
    let context = ClaimStoreContext::new(
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    )
    .unwrap();
    let candidates = NativeReadCandidates::new(context, scope, subject, vec![import]).unwrap();
    (run, grant, candidates, import, event)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_preserves_selected_original_metadata() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let original = fixture::bytes(&run.all["selected_member_base64"]);
    let source = run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            NativeEvidenceSelection::new(import, event, 0).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(source.import_id(), import);
    assert_eq!(source.event_id(), event);
    assert_eq!(source.reference_ordinal(), 0);
    assert_eq!(source.topic(), "/camera/front/raw");
    assert_eq!(
        source.signed_reference().channel_or_topic,
        "/camera/front/raw"
    );
    assert!(source.signed_reference().start_time.is_none());
    assert!(source.signed_reference().end_time.is_none());
    assert!(source.signed_reference().frame_start.is_none());
    assert!(source.signed_reference().frame_end.is_none());
    assert_eq!(source.file_bytes(), u64::try_from(original.len()).unwrap());
    assert_eq!(
        source.content_sha256().as_slice(),
        Sha256::digest(&original).as_slice()
    );
    assert_eq!(source.messages().len(), 2);
    assert_eq!(source.messages()[0].message_order(), 0);
    assert_eq!(source.messages()[1].message_order(), 2);
    assert_eq!(
        std::fs::read(run.directory.0.join("document-10.bin")).unwrap(),
        original
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_refuses_mismatched_import_and_non_member() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let request = HomewalkVerifiedImportRequest::decode(run.wire.as_slice()).unwrap();
    let batch = Uuid::from_slice(&request.candidate_batch_event_id).unwrap();
    let (_, payloads) = fixture::request_and_payloads(&run.all);
    let assertion = engram_core::proto::HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    let document = assertion.documents[0].source.as_ref().unwrap();
    let document_event = Uuid::from_slice(&document.event_id).unwrap();
    for selected in [
        NativeEvidenceSelection::new(Uuid::now_v7(), event, 0).unwrap(),
        NativeEvidenceSelection::new(import, event, 1).unwrap(),
        NativeEvidenceSelection::new(import, batch, 0).unwrap(),
        NativeEvidenceSelection::new(
            import,
            document_event,
            u8::try_from(document.evidence_ref_ordinal.unwrap()).unwrap(),
        )
        .unwrap(),
    ] {
        assert!(run
            .store
            .consume_current_native_evidence(
                grant.secret(),
                &candidates,
                &fixture::profile(),
                &mut run.owner,
                selected
            )
            .await
            .is_err());
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_refuses_current_native_withdrawal() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let mut receiver = fixture::withdrawal_receiver(&run.all).await;
    receiver
        .append(
            run.all["consent"]["append_utf8"]
                .as_str()
                .unwrap()
                .as_bytes(),
            &super::super::setup::unhex(
                run.all["consent"]["append_signature_hex"].as_str().unwrap(),
            ),
        )
        .await
        .unwrap();
    assert!(run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            NativeEvidenceSelection::new(import, event, 0).unwrap()
        )
        .await
        .is_err());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_refuses_catalog_revocation_during_original_io() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let control = run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        run.store
            .consume_current_native_evidence(
                grant.secret(),
                &candidates,
                &fixture::profile(),
                &mut run.owner,
                NativeEvidenceSelection::new(import, event, 0).unwrap(),
            )
            .await
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    control.revoked.store(true, Ordering::SeqCst);
    control.release.notify_one();
    assert!(
        task.await.unwrap().is_err(),
        "prepared metadata must not escape final current catalog checks"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_reverifies_missing_and_changed_originals() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let selected = NativeEvidenceSelection::new(import, event, 0).unwrap();
    let path = run.directory.0.join("document-10.bin");
    let original = std::fs::read(&path).unwrap();
    let initial = run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .unwrap();
    let retained = run.directory.0.join("retained-original.mcap");
    std::fs::rename(&path, &retained).unwrap();
    let missing = run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await;
    std::fs::rename(&retained, &path).unwrap();
    assert!(
        missing.is_err(),
        "cached metadata cannot replace a missing original"
    );

    let mut changed = original.clone();
    changed[0] ^= 1;
    std::fs::write(&path, changed).unwrap();
    let changed = run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await;
    std::fs::write(&path, &original).unwrap();
    assert!(
        changed.is_err(),
        "cached metadata cannot replace changed original bytes"
    );

    let restored = run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .unwrap();
    assert_eq!(restored.content_sha256(), initial.content_sha256());
    assert_eq!(restored.file_bytes(), initial.file_bytes());
    assert_eq!(restored.messages().len(), 2);
    assert_eq!(std::fs::read(path).unwrap(), original);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_observes_signed_withdrawal_during_original_io() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let all = run.all.clone();
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let control = run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        run.store
            .consume_current_native_evidence(
                grant.secret(),
                &candidates,
                &fixture::profile(),
                &mut run.owner,
                NativeEvidenceSelection::new(import, event, 0).unwrap(),
            )
            .await
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    let update = tokio::time::timeout(
        Duration::from_secs(5),
        withdrawal.append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::super::setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        ),
    )
    .await;
    control.release.notify_one();
    let head = update
        .expect("original I/O cannot retain the current-consent effects lock")
        .unwrap();
    assert_eq!(head.revision(), 2);
    assert_eq!(
        head.sha256().as_slice(),
        super::super::setup::unhex(all["consent"]["append_head_sha256"].as_str().unwrap())
    );
    assert!(
        task.await.unwrap().is_err(),
        "buffered metadata must not escape a signed withdrawal committed during original I/O"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_refuses_wrong_kind_and_revoked_memory_grants() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let selected = NativeEvidenceSelection::new(import, event, 0).unwrap();
    let wrong_kind = run
        .store
        .issue(
            fixture::id(&run.all["source_actors"]["model"]),
            SourceRole::Model,
            CapabilityKind::EvidenceRead,
            Duration::from_secs(120),
        )
        .await
        .unwrap();
    assert!(run
        .store
        .consume_current_native_evidence(
            wrong_kind.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .is_err());
    run.store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .unwrap();
    run.store.revoke(grant.grant_id()).await.unwrap();
    assert!(run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_evidence_read_serializes_memory_revocation_during_original_io() {
    let (mut run, grant, candidates, import, event) = admitted().await;
    let mut revoker = fixture::reopen(&run.all).await;
    let admin = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let grant_id = grant.grant_id();
    let selected = NativeEvidenceSelection::new(import, event, 0).unwrap();
    let control = run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let reading = tokio::spawn(async move {
        let result = run
            .store
            .consume_current_native_evidence(
                grant.secret(),
                &candidates,
                &fixture::profile(),
                &mut run.owner,
                selected,
            )
            .await;
        (run, grant, candidates, result)
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    let revoking = tokio::spawn(async move { revoker.revoke(grant_id).await });
    // Observe the actual waiting fingerprint lock, rather than inferring a race
    // from scheduling or a sleep. Public revoke serializes after current use.
    let waiting = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let rows = admin.query(
                "SELECT l.pid FROM pg_catalog.pg_locks l
                 JOIN engram.homewalk_capability_grants g
                 ON l.classid=('x'||substr(encode(g.token_sha256,'hex'),1,8))::bit(32)::bigint::oid
                 AND l.objid=('x'||substr(encode(g.token_sha256,'hex'),9,8))::bit(32)::bigint::oid
                 WHERE g.grant_id=$1 AND l.locktype='advisory' AND l.objsubid=1
                 AND l.database=(SELECT oid FROM pg_catalog.pg_database WHERE datname=current_database())
                 AND NOT l.granted AND l.mode='ExclusiveLock'",
                &[&grant_id],
            ).await.unwrap();
            if !rows.is_empty() {
                assert_eq!(rows.len(), 1);
                break;
            }
            assert!(!revoking.is_finished(), "revocation must wait for current use");
            tokio::task::yield_now().await;
        }
    }).await;
    control.release.notify_one();
    waiting.expect("public MemoryRead revocation must wait on the in-flight read lock");
    let (mut run, grant, candidates, result) = reading.await.unwrap();
    result.unwrap();
    tokio::time::timeout(Duration::from_secs(5), revoking)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(run
        .store
        .consume_current_native_evidence(
            grant.secret(),
            &candidates,
            &fixture::profile(),
            &mut run.owner,
            selected,
        )
        .await
        .is_err());
}
