//! A selected native member retains a genuine MCAP object and signed selector.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::proto::{
    EvidenceReference, HomewalkFailureReason, HomewalkImportPhase, HomewalkImportReceipt,
};
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalogError, EvidenceOperation,
    ExpectedMcapObject, IndexMcap, LocalMcapSource, McapIndexSource, ReadCapability,
    SiteMcapCatalog,
};
use engram_hub::homewalk::admission::{
    HomewalkAdmissionError, HomewalkAdmissionStore, IssuedCapability, NativeImportOwner,
};
use engram_mcap_adapter::{IndexLimits, RawMcapIndex};
use prost::Message;
use sha2::{Digest, Sha256};
use tokio::sync::Notify;
use uuid::Uuid;

use super::fixture;

#[path = "native_mcap_members/evidence_read.rs"]
mod evidence_read;
#[path = "native_mcap_members/source_evidence.rs"]
mod source_evidence;

#[derive(Clone)]
struct CatalogPolicy(fixture::DocumentPolicy, Arc<Control>);

#[derive(Default)]
struct Control {
    revoked: AtomicBool,
    privacy_denied: AtomicBool,
    native_lookups: AtomicUsize,
    pause_source: AtomicBool,
    source_finished: AtomicBool,
    revoke_at_final_check: AtomicBool,
    final_check_observed: AtomicBool,
    reached: Notify,
    release: Notify,
}

impl EvidenceAccessPolicy for CatalogPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        !self.1.revoked.load(Ordering::SeqCst)
            && self.0.authorize_catalog_lookup(
                context,
                EvidenceOperation::OpenEventReference,
                evidence,
            )
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        !self.1.revoked.load(Ordering::SeqCst)
            && !self.1.privacy_denied.load(Ordering::SeqCst)
            && self.0.authorize(
                context,
                EvidenceOperation::OpenEventReference,
                evidence,
                privacy,
            )
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        !self.1.revoked.load(Ordering::SeqCst)
            && self.0.authorize_source(
                context,
                EvidenceOperation::OpenEventReference,
                evidence,
                locator,
            )
    }
}

struct NativePolicy(CatalogPolicy);
impl EvidenceAccessPolicy for NativePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.0 .1.native_lookups.fetch_add(1, Ordering::SeqCst);
        self.0
             .0
            .authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.0 .0.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        if self.0 .1.source_finished.load(Ordering::SeqCst)
            && self.0 .1.revoke_at_final_check.load(Ordering::SeqCst)
        {
            self.0 .1.final_check_observed.store(true, Ordering::SeqCst);
            self.0 .1.revoked.store(true, Ordering::SeqCst);
        }
        self.0
             .0
            .authorize_source(context, operation, evidence, locator)
    }
}

/// Actual descriptor-safe filesystem indexing completes before the test's
/// external read pause. No returned catalog/evidence fact is mocked.
#[derive(Clone)]
struct ControlledSource(LocalMcapSource, Arc<Control>);
impl McapIndexSource for ControlledSource {
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        let result = self.0.index(locator, capability, expected).await;
        self.1.source_finished.store(true, Ordering::SeqCst);
        if self.1.pause_source.swap(false, Ordering::SeqCst) {
            self.1.reached.notify_one();
            tokio::time::timeout(Duration::from_secs(10), self.1.release.notified())
                .await
                .unwrap();
        }
        result
    }
}

type Catalog = SiteMcapCatalog<ControlledSource, CatalogPolicy>;
struct Run {
    all: serde_json::Value,
    store: HomewalkAdmissionStore<'static>,
    owner: NativeImportOwner,
    grants: Vec<IssuedCapability>,
    wire: Vec<u8>,
    directory: fixture::Directory,
    catalog: Arc<Catalog>,
    control: Arc<Control>,
}
impl Run {
    async fn reconcile(&mut self) -> Result<Vec<u8>, HomewalkAdmissionError> {
        self.store
            .reconcile_native_import(
                self.grants[2].secret(),
                "native-mcap-member",
                &self.wire,
                &fixture::profile(),
                &mut self.owner,
            )
            .await
    }
}

async fn prepare(selector: EvidenceReference) -> Run {
    prepare_with_limits(selector, fixture::limits()).await
}

async fn prepare_with_limits(selector: EvidenceReference, limits: NativeMaterialLimits) -> Run {
    prepare_inputs(selector, limits, false).await
}

async fn prepare_inputs(
    selector: EvidenceReference,
    limits: NativeMaterialLimits,
    source_only: bool,
) -> Run {
    let all = if source_only {
        super::source_import::inputs()
    } else {
        fixture::fixture()
    };
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = if source_only {
        fixture::prepare_source_inputs_with_reference(&all, Some(selector)).await
    } else {
        fixture::prepare_with_member_reference(&all, Some(selector)).await
    };
    let context = fixture::context(&all);
    let manifest: serde_json::Value = serde_json::from_slice(&document_manifest).unwrap();
    let id = |name: &str| {
        *Uuid::parse_str(manifest[name].as_str().unwrap())
            .unwrap()
            .as_bytes()
    };
    let evidence_context =
        EvidenceAccessContext::new(id("tenant_id"), id("site_id"), id("actor_id"), "fixture")
            .unwrap();
    let control = Arc::new(Control::default());
    let policy = CatalogPolicy(document_policy, control.clone());
    let source = local_source(&directory);
    let catalog = Arc::new(
        SiteMcapCatalog::with_source(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            evidence_context,
            ControlledSource(source, control.clone()),
            ReadCapability::CatalogLocator,
            policy.clone(),
        )
        .unwrap(),
    );
    let source = &request.import_request.as_ref().unwrap().source_evidence[0];
    let event_id = Uuid::from_slice(&source.event_id).unwrap();
    let original = fixture::bytes(&all["selected_member_base64"]);
    assert_eq!(
        original.as_slice(),
        include_bytes!("../../../../adapters/mcap/fixtures/synthetic-two-channel.mcap")
    );
    let digest = ContentSha256::from_bytes(Sha256::digest(&original).into());
    let indexed = catalog
        .index_mcap(&IndexMcap {
            evidence_id: EvidenceId::new(*event_id.as_bytes()),
            locator: StableLocator::Local(
                LocalLocator::new("native-import-fixture", "document-10.bin").unwrap(),
            ),
            expected_content: Some(digest),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await
        .unwrap();
    assert_eq!(indexed.message_count(), 4);
    store = store.with_mcap_catalog(catalog.clone()).unwrap();
    let wire = if source_only {
        super::source_import::request(&all, request.source_verification_event_id).encode_to_vec()
    } else {
        let wire = request.encode_to_vec();
        store
            .resolve_reviews(grants[2].secret(), &wire, &fixture::profile())
            .await
            .unwrap();
        wire
    };
    let owner = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        NativePolicy(policy),
        if source_only {
            fixture::aa9_installation(&all)
        } else {
            fixture::installation(&all)
        },
        journal,
        limits,
    )
    .unwrap();
    control.source_finished.store(false, Ordering::SeqCst);
    Run {
        all,
        store,
        owner,
        grants,
        wire,
        directory,
        catalog,
        control,
    }
}

fn local_source(directory: &fixture::Directory) -> LocalMcapSource {
    LocalMcapSource::new("native-import-fixture", directory.0.clone(), index_limits()).unwrap()
}

pub(crate) fn index_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 65_536,
        max_record_bytes: 65_536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65_536,
        max_total_decoded_chunk_bytes: 65_536,
        max_schema_records: 16,
        max_schema_bytes: 65_536,
        max_channel_records: 16,
        max_message_records: 256,
        max_message_bytes: 65_536,
        max_metadata_records: 16,
        max_metadata_bytes: 65_536,
        max_string_bytes: 4096,
        max_attachment_records: 16,
    }
}

fn selector() -> EvidenceReference {
    EvidenceReference {
        channel_or_topic: "/camera/front/raw".into(),
        ..Default::default()
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_keeps_signed_selector_through_retry_and_reopen() {
    let Run {
        all,
        mut store,
        mut owner,
        grants,
        wire,
        directory,
        catalog,
        ..
    } = prepare(selector()).await;
    let command =
        engram_core::proto::HomewalkVerifiedImportRequest::decode(wire.as_slice()).unwrap();
    let event_id =
        Uuid::from_slice(&command.import_request.unwrap().source_evidence[0].event_id).unwrap();
    let resolved = catalog.open_event_reference(event_id, 0).await.unwrap();
    assert_eq!(resolved.topic(), "/camera/front/raw");
    assert_eq!(resolved.messages().len(), 2);
    assert!(directory.0.join("document-10.bin").is_file());
    let receipt_wire = store
        .reconcile_native_import(
            grants[2].secret(),
            "native-mcap-member",
            &wire,
            &fixture::profile(),
            &mut owner,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(receipt_wire.as_slice()).unwrap();
    assert_eq!(
        receipt.phase,
        HomewalkImportPhase::ReviewPending as i32,
        "actual MCAP member with catalog-verified signed selector must reach reviewed staging"
    );
    assert!(
        receipt.claim_ids.is_empty()
            && receipt.entity_mappings.is_empty()
            && receipt.projection_receipt_ids.is_empty()
    );
    assert_eq!(
        store
            .reconcile_native_import(
                grants[2].secret(),
                "native-mcap-member",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        receipt_wire
    );
    drop(store);
    let mut reopened = fixture::reopen(&all)
        .await
        .with_mcap_catalog(catalog)
        .unwrap();
    assert_eq!(
        reopened
            .reconcile_native_import(
                grants[2].secret(),
                "native-mcap-member",
                &wire,
                &fixture::profile(),
                &mut owner
            )
            .await
            .unwrap(),
        receipt_wire
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_rechecks_catalog_policy_after_selector_io() {
    let mut run = prepare(selector()).await;
    let control = run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        let result = run.reconcile().await;
        (run, result)
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    control.revoked.store(true, Ordering::SeqCst);
    control.release.notify_one();
    let (_, result) = task.await.unwrap();
    assert_eq!(
        result,
        Err(HomewalkAdmissionError::AccessDenied),
        "catalog policy revoked while original selector I/O was outstanding must deny staging"
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_rechecks_catalog_policy_at_final_stage() {
    let mut run = prepare(selector()).await;
    run.control
        .revoke_at_final_check
        .store(true, Ordering::SeqCst);
    let result = run.reconcile().await;
    assert!(run.control.final_check_observed.load(Ordering::SeqCst));
    assert_eq!(
        result,
        Err(HomewalkAdmissionError::AccessDenied),
        "native policy does not substitute for the separately withdrawn catalog policy"
    );
}

fn receipt(wire: &[u8], phase: HomewalkImportPhase) -> HomewalkImportReceipt {
    let value = HomewalkImportReceipt::decode(wire).unwrap();
    assert_eq!(value.phase, phase as i32);
    assert!(
        value.claim_ids.is_empty()
            && value.entity_mappings.is_empty()
            && value.projection_receipt_ids.is_empty()
    );
    value
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_reopens_missing_original_and_resumes_exact_import() {
    let mut run = prepare(selector()).await;
    let initial = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::ReviewPending,
    );
    let original = run.directory.0.join("document-10.bin");
    let held = run.directory.0.join("retained-original.mcap");
    std::fs::rename(&original, &held).unwrap();
    let pending = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::EvidencePending,
    );
    assert_eq!(initial.import_id, pending.import_id);
    assert_eq!(
        pending.failure.as_ref().unwrap().reason,
        HomewalkFailureReason::RuntimeUnavailable as i32
    );
    assert!(pending.failure.as_ref().unwrap().retryable);
    std::fs::rename(&held, &original).unwrap();
    let resumed = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::ReviewPending,
    );
    assert_eq!(initial.import_id, resumed.import_id);
    assert!(resumed.receipt_revision > pending.receipt_revision);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_quarantines_changed_raw_file_permanently() {
    let mut run = prepare(selector()).await;
    let initial = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::ReviewPending,
    );
    let path = run.directory.0.join("document-10.bin");
    let original = std::fs::read(&path).unwrap();
    let mut changed = original.clone();
    changed[0] ^= 1;
    std::fs::write(&path, changed).unwrap();
    let exact = run.reconcile().await.unwrap();
    let quarantined = receipt(&exact, HomewalkImportPhase::Quarantined);
    assert_eq!(initial.import_id, quarantined.import_id);
    assert_eq!(
        quarantined.failure.as_ref().unwrap().reason,
        HomewalkFailureReason::DigestConflict as i32
    );
    assert!(!quarantined.failure.as_ref().unwrap().retryable);
    std::fs::write(&path, original).unwrap();
    assert_eq!(run.reconcile().await.unwrap(), exact);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_preserves_conjunctive_time_and_frame_selector() {
    let selected = EvidenceReference {
        start_time: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 101,
        }),
        end_time: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 102,
        }),
        frame_start: Some(1),
        frame_end: Some(2),
        ..selector()
    };
    let mut run = prepare(selected).await;
    let command =
        engram_core::proto::HomewalkVerifiedImportRequest::decode(run.wire.as_slice()).unwrap();
    let event =
        Uuid::from_slice(&command.import_request.unwrap().source_evidence[0].event_id).unwrap();
    let resolved = run.catalog.open_event_reference(event, 0).await.unwrap();
    assert_eq!(resolved.messages().len(), 1);
    assert_eq!(resolved.messages()[0].message_order(), 2);
    assert_eq!(resolved.messages()[0].channel_message_order(), 1);
    receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::ReviewPending,
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_quarantines_unknown_signed_topic() {
    let mut run = prepare(EvidenceReference {
        channel_or_topic: "/camera/not-present".into(),
        ..Default::default()
    })
    .await;
    let value = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::Quarantined,
    );
    assert!(!value.failure.unwrap().retryable);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_quarantines_unresolvable_signed_frame() {
    let mut run = prepare(EvidenceReference {
        frame_start: Some(99),
        frame_end: Some(100),
        ..selector()
    })
    .await;
    let value = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::Quarantined,
    );
    assert!(!value.failure.unwrap().retryable);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_retains_capture_but_requires_current_controller() {
    let mut run = prepare(selector()).await;
    let initial = run.reconcile().await.unwrap();
    receipt(&initial, HomewalkImportPhase::ReviewPending);
    run.store.revoke(run.grants[0].grant_id()).await.unwrap();
    assert_eq!(run.reconcile().await.unwrap(), initial);
    run.store.revoke(run.grants[2].grant_id()).await.unwrap();
    assert_eq!(
        run.reconcile().await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}

async fn pause_import(
    mut run: Run,
) -> (
    Arc<Control>,
    tokio::task::JoinHandle<(Run, Result<Vec<u8>, HomewalkAdmissionError>)>,
) {
    let control = run.control.clone();
    control.pause_source.store(true, Ordering::SeqCst);
    let task = tokio::spawn(async move {
        let result = run.reconcile().await;
        (run, result)
    });
    tokio::time::timeout(Duration::from_secs(10), control.reached.notified())
        .await
        .unwrap();
    (control, task)
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_rechecks_current_privacy_after_selector_io() {
    let (control, task) = pause_import(prepare(selector()).await).await;
    control.privacy_denied.store(true, Ordering::SeqCst);
    control.release.notify_one();
    assert_eq!(
        task.await.unwrap().1,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_rechecks_source_visibility_after_selector_io() {
    let run = prepare(selector()).await;
    let command =
        engram_core::proto::HomewalkVerifiedImportRequest::decode(run.wire.as_slice()).unwrap();
    let event =
        Uuid::from_slice(&command.import_request.unwrap().source_evidence[0].event_id).unwrap();
    let admin = super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Install the restrictive test policy before the importer holds relation
    // locks. Flip only its external visibility row while the read is paused;
    // DDL during that pause would wait for the importer instead of changing use.
    admin
        .batch_execute(&format!(
        "CREATE TABLE engram.native_mcap_visibility (allowed boolean NOT NULL);
         INSERT INTO engram.native_mcap_visibility VALUES (true);
         GRANT SELECT ON engram.native_mcap_visibility TO engram_app;
         CREATE POLICY native_mcap_hide ON engram.events AS RESTRICTIVE FOR SELECT TO engram_app
         USING (event_id <> '{event}'::uuid OR (SELECT allowed FROM engram.native_mcap_visibility))"
    ))
        .await
        .unwrap();
    let (control, task) = pause_import(run).await;
    // Disposable PostgreSQL policy owner changes visibility, not admitted bytes.
    admin
        .batch_execute("UPDATE engram.native_mcap_visibility SET allowed=false")
        .await
        .unwrap();
    control.release.notify_one();
    assert_eq!(
        task.await.unwrap().1,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_observes_signed_withdrawal_during_selector_io() {
    let run = prepare(selector()).await;
    let all = run.all.clone();
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    let (control, task) = pause_import(run).await;
    let head = tokio::time::timeout(
        Duration::from_secs(5),
        withdrawal.append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &super::setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        ),
    )
    .await
    .expect("pre-I/O current-consent check cannot retain the effects lock")
    .unwrap();
    assert_eq!(head.revision(), 2);
    assert_eq!(
        head.sha256().as_slice(),
        super::setup::unhex(all["consent"]["append_head_sha256"].as_str().unwrap())
    );
    control.release.notify_one();
    assert_eq!(
        task.await.unwrap().1,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_charges_extra_catalog_read_before_protected_io() {
    let all = fixture::fixture();
    let assertion_wire = super::setup::unhex(all["assertion_hex"].as_str().unwrap());
    let assertion =
        engram_core::proto::HomewalkSourceVerification::decode(assertion_wire.as_slice()).unwrap();
    let selected = fixture::bytes(&all["selected_member_base64"]);
    let declared: u64 = assertion
        .documents
        .iter()
        .map(|d| d.byte_count)
        .chain(assertion.members.iter().map(|m| m.byte_count))
        .sum();
    let mut limits = fixture::limits();
    limits.max_input_bytes = assertion_wire.len()
        + usize::try_from(declared).unwrap()
        + all["material"]["consent_corpus_utf8"]
            .as_str()
            .unwrap()
            .len()
        + selected.len()
        - 1;
    let mut run = prepare_with_limits(selector(), limits).await;
    let value = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::EvidencePending,
    );
    assert!(value.failure.unwrap().retryable);
    assert_eq!(
        run.control.native_lookups.load(Ordering::SeqCst),
        0,
        "the additional actual MCAP selector read is charged before any original-file lookup"
    );
    assert!(!run.control.source_finished.load(Ordering::SeqCst));
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_without_catalog_stores_retryable_pending() {
    let mut run = prepare(selector()).await;
    run.store = fixture::reopen(&run.all).await;
    let waiting = run.reconcile().await.unwrap();
    let pending = receipt(&waiting, HomewalkImportPhase::EvidencePending);
    assert_eq!(
        pending.failure.as_ref().unwrap().reason,
        HomewalkFailureReason::RuntimeUnavailable as i32
    );
    assert!(pending.failure.as_ref().unwrap().retryable);
    assert_eq!(
        run.store
            .get_verified_import(
                run.grants[2].secret(),
                Uuid::from_slice(&pending.import_id).unwrap()
            )
            .await
            .unwrap(),
        Some(waiting)
    );
    run.store = fixture::reopen(&run.all)
        .await
        .with_mcap_catalog(run.catalog.clone())
        .unwrap();
    let resumed = receipt(
        &run.reconcile().await.unwrap(),
        HomewalkImportPhase::ReviewPending,
    );
    assert_eq!(resumed.import_id, pending.import_id);
    assert!(resumed.receipt_revision > pending.receipt_revision);
}
