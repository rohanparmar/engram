//! Public source/enrollment/import composition; synthetic data, real owners.

use engram_core::homewalk_native_material::{verify_native_material, NativeMaterialInputs};
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::{HomewalkFailureReason, HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::{HomewalkAdmissionError, NativeImportOwner};
use engram_hub::homewalk::consent::InstalledConsentAuthority;
use prost::Message;

#[path = "homewalk/controller_revocation.rs"]
mod controller_revocation;
#[path = "homewalk/native_import_fixture.rs"]
mod fixture;
#[path = "homewalk/native_http.rs"]
mod native_http;
#[path = "homewalk/native_mapping.rs"]
mod native_mapping;
#[path = "homewalk/native_mcap_members.rs"]
mod native_mcap_members;
#[path = "homewalk/native_startup.rs"]
mod native_startup;
#[path = "homewalk/native_negative_receipts.rs"]
mod negative_receipts;
#[path = "homewalk/current_consent_setup.rs"]
mod setup;
#[path = "homewalk/source_import.rs"]
mod source_import;

#[test]
fn joined_package_retains_actual_consent_and_installation_bytes() {
    let all = fixture::fixture();
    let documents: Vec<_> = all["material"]["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| fixture::bytes(&v["base64"]))
        .collect();
    let assertion = setup::unhex(all["assertion_hex"].as_str().unwrap());
    let selected = fixture::bytes(&all["selected_member_base64"]);
    let result = verify_native_material(
        NativeMaterialInputs {
            assertion_wire: &assertion,
            documents: std::array::from_fn(|i| documents[i].as_slice()),
            selected_members: &[selected.as_slice()],
            consent_corpus: all["material"]["consent_corpus_utf8"]
                .as_str()
                .unwrap()
                .as_bytes(),
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        fixture::limits(),
    )
    .unwrap();
    assert_eq!(
        result.manifest().raw_sha256_hex(),
        all["consent"]["manifest_sha256"].as_str().unwrap()
    );
    InstalledConsentAuthority::decode(all["authority_profile_utf8"].as_str().unwrap().as_bytes())
        .unwrap();
    let installation = fixture::installation(&all);
    assert_eq!(
        result.historical_request().tenant_id,
        installation.native_tenant_id()
    );
    assert_eq!(
        result.historical_request().site_id,
        installation.native_site_id()
    );
    assert_eq!(
        result.historical_request().purpose,
        installation.native_export_purpose()
    );
    let (request, payloads) = fixture::request_and_payloads(&all);
    let command = request.encode_to_vec();
    let decoded = engram_core::homewalk_ingest::decode_verified_import_request(&command).unwrap();
    engram_core::homewalk_review::correlate_reviews(&decoded, &payloads, &fixture::profile())
        .unwrap();
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_retains_verified_stage_across_retry_and_reopen() {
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
    let wire = request.encode_to_vec();
    store
        .resolve_reviews(grants[2].secret(), &wire, &fixture::profile())
        .await
        .unwrap();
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
    let exact = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-public-tracer",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .expect("actual enrolled original bytes must reach reviewed staging");
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(
        receipt.entity_mappings.is_empty()
            && receipt.claim_ids.is_empty()
            && receipt.projection_receipt_ids.is_empty(),
        "native verification is not mapping, Claim or projection acceptance"
    );
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        exact
    );
    drop(store);
    let mut reopened = fixture::reopen(&all).await;
    assert_eq!(
        reopened
            .get_verified_import(
                grants[2].secret(),
                uuid::Uuid::from_slice(&receipt.import_id).unwrap()
            )
            .await
            .unwrap(),
        Some(exact.clone())
    );
    assert_eq!(
        reopened
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        exact
    );
    let mut changed = request;
    changed.import_request.as_mut().unwrap().imported_revision += 1;
    assert_eq!(
        reopened
            .reconcile_native_import(
                grants[2].secret(),
                "native-public-tracer",
                &changed.encode_to_vec(),
                &fixture::profile(),
                &mut owner
            )
            .await,
        Err(HomewalkAdmissionError::Conflict)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_rechecks_every_original_file_after_verified_staging() {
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
    let wire = request.encode_to_vec();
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
    let initial = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-files",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    let initial = HomewalkImportReceipt::decode(initial.as_slice()).unwrap();
    assert_eq!(initial.phase, HomewalkImportPhase::ReviewPending as i32);
    for index in 0..11 {
        // Ten native roles plus the selected original manifest member. Move
        // only a file this fixture owns; restore its unchanged original bytes.
        let path = directory.0.join(format!("document-{index}.bin"));
        let retained = directory.0.join(format!("retained-{index}.bin"));
        std::fs::rename(&path, &retained).unwrap();
        let waiting = store
            .reconcile_native_import(
                grants[2].secret(),
                "native-files",
                &wire,
                &fixture::profile(),
                &mut owner,
            )
            .await
            .unwrap();
        let waiting = HomewalkImportReceipt::decode(waiting.as_slice()).unwrap();
        assert_eq!(waiting.import_id, initial.import_id);
        assert_eq!(
            waiting.phase,
            HomewalkImportPhase::EvidencePending as i32,
            "original document {index} must be reopened"
        );
        let failure = waiting.failure.as_ref().unwrap();
        assert_eq!(
            failure.reason,
            HomewalkFailureReason::RuntimeUnavailable as i32
        );
        assert!(failure.retryable);
        assert!(waiting.claim_ids.is_empty() && waiting.projection_receipt_ids.is_empty());
        std::fs::rename(&retained, &path).unwrap();
        let resumed = store
            .reconcile_native_import(
                grants[2].secret(),
                "native-files",
                &wire,
                &fixture::profile(),
                &mut owner,
            )
            .await
            .unwrap();
        let resumed = HomewalkImportReceipt::decode(resumed.as_slice()).unwrap();
        assert_eq!(resumed.import_id, initial.import_id);
        assert_eq!(resumed.phase, HomewalkImportPhase::ReviewPending as i32);
        assert!(resumed.receipt_revision > waiting.receipt_revision);
        assert!(resumed.claim_ids.is_empty() && resumed.projection_receipt_ids.is_empty());
    }
}

macro_rules! changed_file_cases {
    ($($name:ident: $index:expr),+ $(,)?) => { $(
        #[tokio::test]
        #[ignore = "fresh dedicated PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
        async fn $name() { quarantines_changed_retained_file($index, false).await; }
    )+ };
}

changed_file_cases! {
    native_import_quarantines_changed_archive: 0,
    native_import_quarantines_changed_session_manifest: 1,
    native_import_quarantines_changed_package_index: 2,
    native_import_quarantines_changed_seal_receipt: 3,
    native_import_quarantines_changed_package_verification_receipt: 4,
    native_import_quarantines_changed_hash_tree: 5,
    native_import_quarantines_changed_tree_projection: 6,
    native_import_quarantines_changed_manifest_validation_receipt: 7,
    native_import_quarantines_changed_consent_receipt: 8,
    native_import_quarantines_changed_export_receipt: 9,
    native_import_quarantines_changed_original_member: 10,
}

#[tokio::test]
#[ignore = "fresh dedicated PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_terminal_retry_requires_current_consent() {
    Box::pin(quarantines_changed_retained_file(0, true)).await;
}

#[tokio::test]
#[ignore = "fresh dedicated PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_negative_receipt_serializes_with_withdrawal() {
    Box::pin(negative_receipts::blocks_withdrawal()).await;
}

async fn quarantines_changed_retained_file(index: usize, withdraw: bool) {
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
    let wire = request.encode_to_vec();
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
    let initial = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-changed-file",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    let initial = HomewalkImportReceipt::decode(initial.as_slice()).unwrap();
    assert_eq!(initial.phase, HomewalkImportPhase::ReviewPending as i32);
    let path = directory.0.join(format!("document-{index}.bin"));
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[0] ^= 1;
    std::fs::write(&path, &changed).unwrap();
    let quarantined = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-changed-file",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(quarantined.as_slice()).unwrap();
    assert_eq!(receipt.import_id, initial.import_id);
    assert_eq!(
        receipt.phase,
        HomewalkImportPhase::Quarantined as i32,
        "tampered original {index}"
    );
    let failure = receipt.failure.as_ref().unwrap();
    assert_eq!(failure.reason, HomewalkFailureReason::DigestConflict as i32);
    assert!(!failure.retryable);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    std::fs::write(path, original).unwrap();
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-changed-file",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        quarantined,
        "quarantine is terminal under the existing immutable import contract"
    );
    if withdraw {
        Box::pin(negative_receipts::withdraw_then_retry(
            &all,
            &mut store,
            &mut owner,
            grants[2].secret(),
            &wire,
            quarantined,
        ))
        .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_observes_withdrawal_committed_during_document_io() {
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
    let reached = std::sync::Arc::new(tokio::sync::Notify::new());
    let (release, wait) = std::sync::mpsc::channel();
    let policy = fixture::PausedDocumentPolicy {
        inner: document_policy,
        reached: reached.clone(),
        release: std::sync::Mutex::new(wait),
        paused: std::sync::atomic::AtomicBool::new(false),
    };
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let wire = request.encode_to_vec();
    let importing = tokio::spawn(async move {
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-withdrawal-race",
                &wire,
                &fixture::profile(),
                &mut owner,
            )
            .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), reached.notified())
        .await
        .expect("actual original source I/O must be reached");
    let head = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        withdrawal.append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        ),
    )
    .await
    .expect("pre-I/O consent transaction must not hold the final effects lock")
    .unwrap();
    assert_eq!(head.revision(), 2);
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(all["consent"]["append_head_sha256"].as_str().unwrap())
    );
    release.send(()).unwrap();
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(5), importing)
            .await
            .unwrap()
            .unwrap(),
        Err(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_rechecks_external_policy_after_final_original_read() {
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
    let revoked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let policy = fixture::FinalReadRevocationPolicy {
        inner: document_policy,
        revoked: revoked.clone(),
        selected_checks: std::sync::atomic::AtomicUsize::new(0),
    };
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let result = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-final-policy",
            &request.encode_to_vec(),
            &fixture::profile(),
            &mut owner,
        )
        .await;
    assert!(
        revoked.load(std::sync::atomic::Ordering::SeqCst),
        "must reach the final selected member post-read policy boundary"
    );
    assert_eq!(
        result,
        Err(HomewalkAdmissionError::AccessDenied),
        "the earlier read approval cannot authorize later journal effects"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_preflights_declared_member_against_decoded_archive_budget() {
    preflights_declared_member_budget(false).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_preflights_declared_member_against_tree_member_budget() {
    preflights_declared_member_budget(true).await;
}

async fn preflights_declared_member_budget(tree: bool) {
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
    let lookups = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let policy = fixture::CountingDocumentPolicy {
        inner: document_policy,
        lookups: lookups.clone(),
    };
    let mut limits = fixture::limits();
    let maximum = fixture::bytes(&all["selected_member_base64"]).len() - 1;
    if tree {
        limits.tree.max_member_bytes = u64::try_from(maximum).unwrap();
    } else {
        limits.archive.max_decoded_bytes = maximum;
    }
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        policy,
        fixture::installation(&all),
        journal,
        limits,
    )
    .unwrap();
    let result = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-preflight-budget",
            &request.encode_to_vec(),
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    assert_eq!(
        lookups.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "known over-budget original member must fail before protected lookup/I/O"
    );
    let receipt = HomewalkImportReceipt::decode(result.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(receipt.failure.as_ref().unwrap().retryable);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_import_keeps_historical_capture_but_requires_current_controller() {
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
    let before = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-current-controller",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    assert_eq!(
        HomewalkImportReceipt::decode(before.as_slice())
            .unwrap()
            .phase,
        HomewalkImportPhase::ReviewPending as i32
    );
    // Capture admission grants are immutable source attribution, not current
    // source-use consent. Their revocation prevents append, not retained reads.
    store.revoke(grants[0].grant_id()).await.unwrap();
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-current-controller",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        before
    );
    store.revoke(grants[2].grant_id()).await.unwrap();
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-current-controller",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}
