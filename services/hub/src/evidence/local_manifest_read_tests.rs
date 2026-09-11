//! Read-only policy and exact-content source interfaces, with no database.
use super::*;

fn context() -> EvidenceAccessContext {
    EvidenceAccessContext::new([1; 16], [2; 16], [3; 16], "read-fixture").unwrap()
}

#[test]
fn read_policy_refuses_index_without_changing_exact_read_scope() {
    let context = context();
    let evidence = EvidenceId::new([4; 16]);
    let locator = StableLocator::Local(LocalLocator::new("fixture", "source.mcap").unwrap());
    let mut policy = LocalManifestEvidencePolicy::single(
        context.clone(),
        evidence,
        locator.clone(),
        PrivacyClass::SensitivePersonal,
    );
    policy.read_only = true;
    assert!(!policy.authorize_catalog_lookup(&context, EvidenceOperation::Index, evidence));
    assert!(!policy.authorize(
        &context,
        EvidenceOperation::Index,
        evidence,
        PrivacyClass::SensitivePersonal
    ));
    assert!(!policy.authorize_source(&context, EvidenceOperation::Index, evidence, &locator));
    assert!(policy.authorize(
        &context,
        EvidenceOperation::OpenEventReference,
        evidence,
        PrivacyClass::SensitivePersonal
    ));
    assert!(policy.authorize_source(
        &context,
        EvidenceOperation::OpenEventReference,
        evidence,
        &locator
    ));
    let other = EvidenceAccessContext::new([1; 16], [2; 16], [5; 16], "read-fixture").unwrap();
    assert!(!policy.authorize_catalog_lookup(
        &other,
        EvidenceOperation::OpenEventReference,
        evidence
    ));
    assert!(!policy.authorize(
        &context,
        EvidenceOperation::OpenEventReference,
        evidence,
        PrivacyClass::Public
    ));
}

#[tokio::test]
async fn manifest_source_rejects_different_catalog_digest_before_file_read() {
    let locator = StableLocator::Local(LocalLocator::new("fixture", "absent.mcap").unwrap());
    // No source read is permitted in this case; explicit tiny parser budgets.
    let limits = IndexLimits {
        max_file_bytes: 1,
        max_record_bytes: 1,
        max_chunks: 1,
        max_decoded_chunk_bytes: 1,
        max_total_decoded_chunk_bytes: 1,
        max_schema_records: 1,
        max_schema_bytes: 1,
        max_channel_records: 1,
        max_message_records: 1,
        max_message_bytes: 1,
        max_metadata_records: 1,
        max_metadata_bytes: 1,
        max_string_bytes: 1,
        max_attachment_records: 1,
    };
    let source = ManifestMcapSource {
        source: LocalMcapSource::new("fixture", std::env::temp_dir(), limits).unwrap(),
        content: HashMap::from([(locator.clone(), ContentSha256::from_bytes([1; 32]))]),
    };
    let result = source
        .index(
            &locator,
            &ReadCapability::CatalogLocator,
            ExpectedMcapObject::new(ContentSha256::from_bytes([2; 32]), Some(1)),
        )
        .await;
    assert!(matches!(result, Err(EvidenceCatalogError::ContentChanged)));
}
