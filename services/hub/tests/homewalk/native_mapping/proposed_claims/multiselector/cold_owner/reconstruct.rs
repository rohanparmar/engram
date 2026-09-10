//! Read-only constructor recipe: no enrollment, source append or catalog indexing.

use std::path::Path;
use std::sync::Arc;

use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::HomewalkVerifiedImportRequest;
use engram_core::signature::KeyValidity;
use engram_evidence::EvidenceId;
use engram_hub::evidence::{LocalMcapSource, ReadCapability, SiteMcapCatalog};
use engram_hub::homewalk::admission::{
    CapabilitySecret, HomewalkAdmissionError, HomewalkAdmissionStore, NativeImportOwner,
};
use engram_hub::homewalk::consent::{CurrentConsentJournal, InstalledConsentAuthority};
use engram_hub::homewalk::identities::NativeIdentityMappingOwner;
use prost::Message;
use serde_json::Value;

use super::super::super::super::{self as mapping, fixture};

pub(super) struct Receiving {
    store: HomewalkAdmissionStore<'static>,
    owner: NativeImportOwner,
}

impl Receiving {
    pub(super) async fn retry(&mut self, root: &Path) -> Result<Vec<u8>, HomewalkAdmissionError> {
        let secret = CapabilitySecret::from_header(
            &std::fs::read_to_string(root.join("import-header.private")).unwrap(),
        )
        .unwrap();
        let command = std::fs::read(root.join("exact-command.pb")).unwrap();
        let profile = WorldMemoryProfile::decode_exact(
            std::fs::read(root.join("world-profile.json")).unwrap(),
        )
        .unwrap();
        self.store
            .reconcile_native_import(
                &secret,
                "native-subject-mapping",
                &command,
                &profile,
                &mut self.owner,
            )
            .await
    }
}

pub(super) async fn open(root: &Path) -> Receiving {
    let all: Value =
        serde_json::from_slice(&std::fs::read(root.join("receiving-fixture.json")).unwrap())
            .unwrap();
    let base_manifest = std::fs::read(root.join("documents.json")).unwrap();
    let (manifest, context) = mapping::mapping_manifest(&base_manifest);
    let request = HomewalkVerifiedImportRequest::decode(
        std::fs::read(root.join("exact-command.pb"))
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let policy = mapping::Policy {
        base: fixture::DocumentPolicy::from_retained_manifest(&base_manifest),
        context: context.clone(),
        parents: request
            .import_request
            .as_ref()
            .unwrap()
            .source_evidence
            .iter()
            .map(|source| {
                EvidenceId::new(
                    uuid::Uuid::from_slice(&source.event_id)
                        .unwrap()
                        .into_bytes(),
                )
            })
            .collect(),
        control: Arc::new(mapping::Control::default()),
    };
    let consent = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let mappings = NativeIdentityMappingOwner::from_trusted_local(
        &fixture::context(&all),
        bridge,
        fixture::key(bridge),
        KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        mapping::model_context(&all),
        mapping::receiving_policy(),
    )
    .unwrap()
    .with_proposed_claims(mapping::proposed_claims::receiving_claim_policy(&all));
    let catalog = SiteMcapCatalog::with_source(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context,
        LocalMcapSource::new(
            "native-import-fixture",
            root.to_path_buf(),
            mapping::mcap_index_limits(),
        )
        .unwrap(),
        ReadCapability::CatalogLocator,
        policy.clone(),
    )
    .unwrap();
    let owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &serde_json::to_vec(&manifest).unwrap(),
        root,
        policy,
        fixture::installation(&all),
        consent,
        mapping::mapping_limits(&all),
    )
    .unwrap()
    .with_reviewed_mappings(mappings);
    Receiving {
        store: fixture::reopen(&all)
            .await
            .with_mcap_catalog(Arc::new(catalog))
            .unwrap(),
        owner,
    }
}
