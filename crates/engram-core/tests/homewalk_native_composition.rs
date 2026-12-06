use engram_core::homewalk_native_access_receipts::{decode_consent_receipt, decode_export_receipt};
use engram_core::homewalk_native_archive::{
    decode_native_archive, NativeArchive, NativeArchiveLimits,
};
use engram_core::homewalk_native_consent::{
    decode_consent_corpus, evaluate_consistency, ConsentRequest, NativeConsentError,
};
use engram_core::homewalk_native_index::decode_package_index;
use engram_core::homewalk_native_manifest::{
    decode_manifest_validation_receipt, decode_session_manifest, ManifestParseLimits,
    ManifestValidationInputs, NativeSessionManifest,
};
use engram_core::homewalk_native_observations::decode_ar_anchor;
use engram_core::homewalk_native_seal::{
    verify_package_receipts, NativeAuthenticationConsistency, NativeSealAuthenticationInput,
    NativeSealError,
};
use engram_core::homewalk_native_tree::{
    verify_full_hash_tree, NativeTreeConsistency, NativeTreeInputs, NativeTreeLimits,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

const ROLES: [&str; 10] = [
    "ARCHIVE",
    "SESSION_MANIFEST",
    "PACKAGE_INDEX",
    "SEAL_RECEIPT",
    "PACKAGE_VERIFICATION_RECEIPT",
    "HASH_TREE",
    "TREE_VERIFICATION_RECEIPT",
    "MANIFEST_VALIDATION_RECEIPT",
    "CONSENT_RECEIPT",
    "EXPORT_RECEIPT",
];

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-composition.json"
    ))
    .unwrap()
}

fn decode(encoded: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut count) = (0u32, 0u8);
    let mut output = Vec::new();
    for c in encoded.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::try_from(alphabet.iter().position(|v| *v == c).unwrap()).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push(u8::try_from((bits >> count) & 255).unwrap());
        }
    }
    output
}

fn document(value: &Value, role: &str) -> Vec<u8> {
    let entry = value["documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["role"] == role)
        .unwrap();
    decode(entry["base64"].as_str().unwrap())
}

fn archive(raw: &[u8]) -> NativeArchive<'_> {
    decode_native_archive(
        raw,
        NativeArchiveLimits {
            max_archive_bytes: 1_048_576,
            max_decoded_bytes: 1_048_576,
            max_members: 64,
        },
    )
    .unwrap()
}

fn hash(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}

fn manifest(archive: &NativeArchive<'_>, value: &Value) -> NativeSessionManifest {
    let manifest_raw = document(value, "SESSION_MANIFEST");
    assert_eq!(
        archive
            .member_by_path("manifest/session.json")
            .unwrap()
            .decoded_bytes(),
        manifest_raw
    );
    let manifest = decode_session_manifest(
        &manifest_raw,
        ManifestParseLimits::new(manifest_raw.len(), 64).unwrap(),
    )
    .unwrap();
    assert_eq!(manifest.session_id(), archive.index().session_id());
    assert_eq!(
        manifest.raw_sha256_hex(),
        archive.index().session_manifest_sha256()
    );
    assert_ne!(manifest.raw_sha256_hex(), manifest.manifest_sha256_hex());
    let raw = document(value, "MANIFEST_VALIDATION_RECEIPT");
    let receipt = decode_manifest_validation_receipt(
        &raw,
        &manifest,
        &ManifestValidationInputs::pinned_fceb11b(),
        ManifestParseLimits::new(raw.len(), 64).unwrap(),
    )
    .unwrap();
    assert_eq!(
        receipt.receipt_sha256_hex(),
        value["expected"]["manifest_receipt_sha256"]
    );
    for artifact in manifest.artifacts() {
        let member = archive
            .member_by_artifact_id(artifact.artifact_id())
            .unwrap()
            .unwrap();
        assert_eq!(hash(member.decoded_bytes()), artifact.sha256_hex());
        assert_eq!(
            u64::try_from(member.decoded_bytes().len()).unwrap(),
            artifact.byte_count()
        );
        assert_eq!(artifact.privacy_label(), manifest.privacy_label());
    }
    manifest
}

fn tree(archive: &NativeArchive<'_>, value: &Value) -> NativeTreeConsistency {
    let members = archive
        .members()
        .iter()
        .map(|member| (member.path(), member.decoded_bytes()))
        .collect();
    let tree_raw = document(value, "HASH_TREE");
    let projection = document(value, "TREE_VERIFICATION_RECEIPT");
    let result = verify_full_hash_tree(
        NativeTreeInputs {
            tree_document: &tree_raw,
            verification_document: &projection,
            archive_sha256: archive.archive_sha256(),
            index: archive.index(),
            members: &members,
        },
        NativeTreeLimits {
            max_document_bytes: 1_048_576,
            max_json_nodes: 10_000,
            max_json_depth: 64,
            max_leaves: 64,
            max_tree_nodes: 128,
            max_parent_digests: 128,
            max_member_bytes: 1_048_576,
            max_selected_bytes: 1_048_576,
            max_leaf_bytes: 1_048_576,
        },
    )
    .unwrap();
    assert_eq!(result.leaf_count(), 7);
    assert_eq!(result.index_exact_sha256(), archive.index().exact_sha256());
    result
}

fn historical_receipts(manifest: &NativeSessionManifest, value: &Value) {
    let raw = value["consent_corpus_utf8"].as_str().unwrap().as_bytes();
    let corpus = decode_consent_corpus(raw, raw.len()).unwrap();
    let request: ConsentRequest = serde_json::from_value(value["consent_request"].clone()).unwrap();
    assert_eq!(corpus.site_id(), manifest.site_id());
    assert_eq!(corpus.session_id(), manifest.session_id());
    assert_eq!(
        corpus.participant_ids().collect::<Vec<_>>(),
        manifest.participant_ids().collect::<Vec<_>>()
    );
    let evaluated = evaluate_consistency(&corpus, &request).unwrap();
    let raw = document(value, "CONSENT_RECEIPT");
    assert_eq!(evaluated.canonical_receipt_bytes(), raw);
    let receipt = decode_consent_receipt(&raw, raw.len()).unwrap();
    assert_eq!(
        receipt.consent_record_sha256(),
        evaluated.selected_consent_sha256()
    );
    assert_eq!(receipt.participant_ids(), evaluated.participant_ids());
    let raw = document(value, "EXPORT_RECEIPT");
    let exported = decode_export_receipt(&raw, raw.len()).unwrap();
    assert_eq!(
        exported.label_sha256(),
        hash(manifest.privacy_canonical_bytes())
    );
    assert_eq!(exported.site_id(), corpus.site_id());
    assert_eq!(exported.tenant_id(), corpus.tenant_id());
    assert_eq!(exported.purpose(), receipt.purpose());
    assert_eq!(exported.evaluated_at_utc(), receipt.commit_at_utc());
}

fn anchor(archive: &NativeArchive<'_>, manifest: &NativeSessionManifest, value: &Value) {
    let path = value["member_paths"]["anchor"].as_str().unwrap();
    let raw = archive.member_by_path(path).unwrap().decoded_bytes();
    let anchor = decode_ar_anchor(raw, raw.len()).unwrap();
    assert_eq!(anchor.session_id(), manifest.session_id());
    assert_eq!(
        archive.index().entry_by_path(path).unwrap().artifact_id(),
        Some(anchor.artifact_id())
    );
    assert_eq!(
        anchor.anchors()[0].anchor_id(),
        value["expected"]["anchor_id"]
    );
    assert_eq!(anchor.privacy_label(), manifest.privacy_label());
    let source = manifest
        .artifacts()
        .iter()
        .find(|artifact| artifact.artifact_id() == anchor.source_artifact_id())
        .unwrap();
    assert_eq!(source.sha256_hex(), anchor.source_content_sha256());
    assert_eq!(source.sha256_hex(), value["expected"]["mcap_sha256"]);
    // Index-only AR source artifact is not silently promoted to a manifest role.
    assert!(!manifest
        .artifacts()
        .iter()
        .any(|artifact| artifact.artifact_id() == anchor.artifact_id()));
    assert_ne!(anchor.raw_sha256(), anchor.artifact_sha256());
}

fn all_consumers(value: &Value) {
    let documents = value["documents"].as_array().unwrap();
    assert_eq!(documents.len(), ROLES.len());
    for (item, role) in documents.iter().zip(ROLES) {
        assert_eq!(item["role"], role);
        let raw = document(value, role);
        assert_eq!(hash(&raw), item["exact_sha256"]);
        assert_eq!(u64::try_from(raw.len()).unwrap(), item["byte_count"]);
    }
    let raw = document(value, "ARCHIVE");
    let archive = archive(&raw);
    let index_raw = document(value, "PACKAGE_INDEX");
    let index = decode_package_index(&index_raw, index_raw.len()).unwrap();
    assert_eq!(index.exact_bytes(), archive.index().exact_bytes());
    assert_ne!(index.exact_sha256(), index.index_sha256());
    assert_ne!(index.index_sha256(), index.content_sha256());
    let manifest = manifest(&archive, value);
    let tree = tree(&archive, value);
    let seal = document(value, "SEAL_RECEIPT");
    let verification = document(value, "PACKAGE_VERIFICATION_RECEIPT");
    let receipts = verify_package_receipts(
        &seal,
        &verification,
        &archive,
        &tree,
        NativeSealAuthenticationInput::NotConfigured,
        1_048_576,
    )
    .unwrap();
    assert_eq!(
        receipts.authentication(),
        NativeAuthenticationConsistency::NotConfigured
    );
    assert_eq!(
        receipts.seal_receipt_sha256_hex(),
        value["expected"]["seal_receipt_sha256"]
    );
    historical_receipts(&manifest, value);
    anchor(&archive, &manifest, value);
}

#[test]
fn exact_archive_manifest_is_valid_native_session_metadata() {
    all_consumers(&fixture());
}

#[test]
fn independent_other_scope_is_also_consistent_but_receipts_cannot_cross_compose() {
    let value = fixture();
    let other = &value["other_scope"];
    all_consumers(other);
    let raw = document(&value, "ARCHIVE");
    let archive = archive(&raw);
    let checked_tree = tree(&archive, &value);
    assert_eq!(
        verify_package_receipts(
            &document(other, "SEAL_RECEIPT"),
            &document(other, "PACKAGE_VERIFICATION_RECEIPT"),
            &archive,
            &checked_tree,
            NativeSealAuthenticationInput::NotConfigured,
            1_048_576
        )
        .unwrap_err(),
        NativeSealError::MetadataMismatch
    );
    let actual_manifest = manifest(&archive, &value);
    let other_validation = document(other, "MANIFEST_VALIDATION_RECEIPT");
    assert!(decode_manifest_validation_receipt(
        &other_validation,
        &actual_manifest,
        &ManifestValidationInputs::pinned_fceb11b(),
        ManifestParseLimits::new(other_validation.len(), 64).unwrap()
    )
    .is_err());
}

#[test]
fn individually_valid_historical_receipts_still_require_exact_owner_correlations() {
    let value = fixture();
    let other = &value["other_scope"];
    let raw = document(&value, "ARCHIVE");
    let archive = archive(&raw);
    let manifest = manifest(&archive, &value);
    let raw = document(other, "EXPORT_RECEIPT");
    let other_export = decode_export_receipt(&raw, raw.len()).unwrap();
    assert_ne!(
        other_export.label_sha256(),
        hash(manifest.privacy_canonical_bytes())
    );
    assert_ne!(other_export.site_id(), manifest.site_id());
    let raw = value["consent_corpus_utf8"].as_str().unwrap().as_bytes();
    let corpus = decode_consent_corpus(raw, raw.len()).unwrap();
    let own_request = serde_json::from_value(value["consent_request"].clone()).unwrap();
    let own = evaluate_consistency(&corpus, &own_request).unwrap();
    let raw = document(other, "CONSENT_RECEIPT");
    let other_receipt = decode_consent_receipt(&raw, raw.len()).unwrap();
    assert_ne!(own.canonical_receipt_bytes(), raw);
    assert_ne!(
        own.selected_consent_sha256(),
        other_receipt.consent_record_sha256()
    );
    let request = serde_json::from_value(other["consent_request"].clone()).unwrap();
    assert_eq!(
        evaluate_consistency(&corpus, &request).unwrap_err(),
        NativeConsentError::ScopeMismatch
    );
}

#[test]
fn retained_future_revocation_denies_later_evaluation_without_rewriting_old_receipt() {
    let value = fixture();
    let raw = value["consent_corpus_utf8"].as_str().unwrap().as_bytes();
    let corpus = decode_consent_corpus(raw, raw.len()).unwrap();
    let mut request: ConsentRequest =
        serde_json::from_value(value["consent_request"].clone()).unwrap();
    let original = evaluate_consistency(&corpus, &request).unwrap();
    request.commit_at_utc = "2026-06-01T00:00:00Z".into();
    assert_eq!(
        evaluate_consistency(&corpus, &request).unwrap_err(),
        NativeConsentError::RevocationRace
    );
    assert_eq!(
        original.canonical_receipt_bytes(),
        document(&value, "CONSENT_RECEIPT")
    );
}
