//! Constructor seam only; no source is admitted and the evidence policy denies use.

use super::Fixture;
use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_core::proto::PrivacyClass;
use engram_evidence::{EvidenceId, PrivacyClass as EvidencePrivacy, StableLocator};
use engram_hub::evidence::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation};
use engram_hub::homewalk::admission::{LocalHomewalkContext, NativeImportOwner};
use serde_json::json;
use uuid::Uuid;

struct DeniedEvidence;
impl EvidenceAccessPolicy for DeniedEvidence {
    fn authorize_catalog_lookup(
        &self,
        _: &EvidenceAccessContext,
        _: EvidenceOperation,
        _: EvidenceId,
    ) -> bool {
        false
    }
    fn authorize(
        &self,
        _: &EvidenceAccessContext,
        _: EvidenceOperation,
        _: EvidenceId,
        _: EvidencePrivacy,
    ) -> bool {
        false
    }
    fn authorize_source(
        &self,
        _: &EvidenceAccessContext,
        _: EvidenceOperation,
        _: EvidenceId,
        _: &StableLocator,
    ) -> bool {
        false
    }
}

#[test]
fn personal_owner_is_constructed_without_a_participant_receiver_or_journal() {
    let mut fixture = Fixture::new();
    let tenant = Uuid::parse_str(fixture.descriptor["engram_tenant_id"].as_str().unwrap()).unwrap();
    let site = Uuid::parse_str(fixture.descriptor["engram_site_id"].as_str().unwrap()).unwrap();
    let operator =
        Uuid::parse_str(fixture.personal["controller_actor_id"].as_str().unwrap()).unwrap();
    let context = LocalHomewalkContext::new(
        tenant,
        site,
        operator,
        "memory-demo",
        "homewalk-synthetic",
        PrivacyClass::SensitivePersonal,
        &[],
    )
    .unwrap();
    // Independent Python hash of the literal synthetic context tuple; not a grant.
    let fingerprint = "605a687ab1f46cb20addcdf20a3a8ceef64222c37e59e427769a91d6d2aece52";
    fixture.descriptor["source_profile_sha256"] = fingerprint.into();
    fixture.personal["source_profile_sha256"] = fingerprint.into();
    let directory = std::env::temp_dir().join(format!("engram-personal-owner-{}", Uuid::now_v7()));
    std::fs::create_dir(&directory).unwrap();
    let manifest = serde_json::to_vec(&json!({
        "profile":"engram.local-native-documents/v1","root_id":"synthetic-owner",
        "tenant_id":tenant,"site_id":site,"actor_id":operator,"purpose":"memory-demo",
        "maximum_document_bytes":1024,
        "entries":[{"evidence_id":Uuid::now_v7(),"relative_path":"absent.json"}]
    }))
    .unwrap();
    let limits = NativeMaterialLimits {
        max_input_bytes: 1024,
        max_document_bytes: 1024,
        max_corpus_bytes: 0,
        archive: NativeArchiveLimits {
            max_archive_bytes: 1024,
            max_decoded_bytes: 1024,
            max_members: 16,
        },
        tree: NativeTreeLimits {
            max_document_bytes: 1024,
            max_json_nodes: 100,
            max_json_depth: 8,
            max_leaves: 16,
            max_tree_nodes: 33,
            max_parent_digests: 8,
            max_member_bytes: 1024,
            max_selected_bytes: 1024,
            max_leaf_bytes: 1024,
        },
    };
    let mut participant_budget = limits;
    participant_budget.max_corpus_bytes = 1;
    assert!(
        NativeImportOwner::from_personal_local_sources(
            &context,
            &manifest,
            &directory,
            DeniedEvidence,
            fixture.install().unwrap(),
            participant_budget,
        )
        .is_err(),
        "personal ownership must not accept a participant corpus budget"
    );
    let installed = NativeImportOwner::from_personal_local_sources(
        &context,
        &manifest,
        &directory,
        DeniedEvidence,
        fixture.install().unwrap(),
        limits,
    )
    .unwrap();
    assert_eq!(format!("{installed:?}"), "NativeImportOwner([REDACTED])");
    drop(installed);
    std::fs::remove_dir(directory).unwrap();
}
