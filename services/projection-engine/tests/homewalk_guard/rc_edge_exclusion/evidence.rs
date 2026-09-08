//! Real signed source admission and original-file catalog open; no SQL sidecar seeds.

use super::super::*;
use engram_core::proto::{EvidenceKind, EvidenceReference};
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation, IndexMcap, LocalSiteMcapCatalog,
};
use engram_mcap_adapter::IndexLimits;
use sha2::{Digest, Sha256};

const ROOT: &str = "rc-edge-fixture";
const FILE: &str = "synthetic-two-channel.mcap";

pub(super) async fn admit_and_open() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../adapters/mcap/fixtures")
        .canonicalize()
        .unwrap();
    let bytes = std::fs::read(root.join(FILE)).unwrap();
    let digest = ContentSha256::from_bytes(Sha256::digest(&bytes).into());
    let wire = signed_mcap(&bytes, digest);
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(
        &url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    assert!(matches!(
        ledger
            .append_local_candidate_batch(&[&wire])
            .await
            .unwrap()
            .results[0]
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let catalog =
        LocalSiteMcapCatalog::new(&url, access(), ROOT, root, limits(), OriginalFixture).unwrap();
    let receipt = catalog
        .index_mcap(&IndexMcap {
            evidence_id: evidence(),
            locator: locator(),
            expected_content: Some(digest),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await
        .unwrap();
    assert_eq!(receipt.message_count(), 4);
    // This actual public open persists the exact admitted Event/ordinal selector.
    assert_eq!(
        catalog
            .open_event_reference(id(32), 0)
            .await
            .unwrap()
            .messages()
            .len(),
        2
    );
}

fn signed_mcap(bytes: &[u8], digest: ContentSha256) -> Vec<u8> {
    let mut event = EventEnvelope::decode(signed_source(false).as_slice()).unwrap();
    event.event_id = id(32).as_bytes().to_vec();
    event.content_hash.clear();
    event.signature = None;
    event.evidence_refs = vec![EvidenceReference {
        evidence_id: id(33).as_bytes().to_vec(),
        channel_or_topic: "/camera/front/raw".into(),
        ..Default::default()
    }];
    let payload = event.payload.as_mut().unwrap();
    let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    object.evidence_id = id(33).as_bytes().to_vec();
    object.kind = EvidenceKind::Mcap as i32;
    object.uri = "engram://rc-edge-fixture/original".into();
    object.mime_type = "application/mcap".into();
    object.byte_size = bytes.len().try_into().unwrap();
    object.sha256 = digest.as_bytes().to_vec();
    object.encrypted = false;
    object.key_reference.clear();
    payload.value = object.encode_to_vec();
    let key = signing_key(4);
    let admission = SchemaAdmission::new(source_schema_registrations()).unwrap();
    let wire = event.encode_to_vec();
    sign(
        &admission.decode(&wire).unwrap(),
        &SigningKeyRecord::new(&key, validity()),
    )
    .unwrap()
    .wire()
    .to_vec()
}

fn evidence() -> EvidenceId {
    EvidenceId::new(id(33).into_bytes())
}
fn access() -> EvidenceAccessContext {
    EvidenceAccessContext::new(
        id(2).into_bytes(),
        id(3).into_bytes(),
        id(4).into_bytes(),
        "fixture",
    )
    .unwrap()
}
fn locator() -> StableLocator {
    StableLocator::Local(LocalLocator::new(ROOT, FILE).unwrap())
}

// Exact local fixture policy at the established public policy seam.
#[derive(Clone)]
struct OriginalFixture;
impl EvidenceAccessPolicy for OriginalFixture {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        id: EvidenceId,
    ) -> bool {
        context == &access() && id == evidence()
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, id)
            && privacy == PrivacyClass::SensitivePersonal
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        id: EvidenceId,
        source: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, id) && source == &locator()
    }
}

fn limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 65536,
        max_record_bytes: 65536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65536,
        max_total_decoded_chunk_bytes: 65536,
        max_schema_records: 16,
        max_schema_bytes: 65536,
        max_channel_records: 16,
        max_message_records: 16,
        max_message_bytes: 65536,
        max_metadata_records: 16,
        max_metadata_bytes: 65536,
        max_string_bytes: 65536,
        max_attachment_records: 16,
    }
}
