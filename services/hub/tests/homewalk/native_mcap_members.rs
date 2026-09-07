//! A selected native member retains a genuine MCAP object and signed selector.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use engram_core::proto::{EvidenceReference, HomewalkImportPhase, HomewalkImportReceipt};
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

#[derive(Clone)]
struct CatalogPolicy(fixture::DocumentPolicy, Arc<Control>);

#[derive(Default)]
struct Control {
    revoked: AtomicBool,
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
    let all = fixture::fixture();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_with_member_reference(&all, Some(selector)).await;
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
    let wire = request.encode_to_vec();
    store
        .resolve_reviews(grants[2].secret(), &wire, &fixture::profile())
        .await
        .unwrap();
    let owner = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        NativePolicy(policy),
        fixture::installation(&all),
        journal,
        fixture::limits(),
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
    LocalMcapSource::new(
        "native-import-fixture",
        directory.0.clone(),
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
        },
    )
    .unwrap()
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
