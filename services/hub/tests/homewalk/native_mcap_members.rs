//! A selected native member retains a genuine MCAP object and signed selector.

use std::sync::Arc;

use engram_core::proto::{EvidenceReference, HomewalkImportPhase, HomewalkImportReceipt};
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation, IndexMcap, LocalSiteMcapCatalog,
};
use engram_hub::homewalk::admission::NativeImportOwner;
use engram_mcap_adapter::IndexLimits;
use prost::Message;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::fixture;

#[derive(Clone)]
struct CatalogPolicy(fixture::DocumentPolicy);

impl EvidenceAccessPolicy for CatalogPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.0
            .authorize_catalog_lookup(context, EvidenceOperation::OpenEventReference, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.0.authorize(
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
        self.0.authorize_source(
            context,
            EvidenceOperation::OpenEventReference,
            evidence,
            locator,
        )
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mcap_member_keeps_signed_selector_through_retry_and_reopen() {
    let all = fixture::fixture();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_with_member_reference(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/camera/front/raw".into(),
            ..Default::default()
        }),
    )
    .await;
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
    let catalog = Arc::new(
        LocalSiteMcapCatalog::new(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            evidence_context,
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
            CatalogPolicy(document_policy.clone()),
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
    let content = ContentSha256::from_bytes(Sha256::digest(&original).into());
    let indexed = catalog
        .index_mcap(&IndexMcap {
            evidence_id: EvidenceId::new(*event_id.as_bytes()),
            locator: StableLocator::Local(
                LocalLocator::new("native-import-fixture", "document-10.bin").unwrap(),
            ),
            expected_content: Some(content),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await
        .unwrap();
    assert_eq!(indexed.message_count(), 4);
    let resolved = catalog.open_event_reference(event_id, 0).await.unwrap();
    assert_eq!(resolved.topic(), "/camera/front/raw");
    assert_eq!(resolved.messages().len(), 2);
    assert_eq!(resolved.content(), content);
    store = store.with_mcap_catalog(catalog.clone()).unwrap();
    let wire = request.encode_to_vec();
    store
        .resolve_reviews(grants[2].secret(), &wire, &fixture::profile())
        .await
        .unwrap();
    let mut owner = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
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
