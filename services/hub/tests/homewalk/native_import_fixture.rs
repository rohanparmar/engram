//! Synthetic original-byte inputs, admitted only through real public owners.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::SigningKey;
use engram_core::event::{
    evidence_object_schema_registration, EventSchemaRegistration, SchemaAdmission,
};
use engram_core::homewalk_admission::{
    candidate_assessment_schema_registration, candidate_batch_schema_registration,
    review_schema_registration, source_schema_registrations,
    source_verification_schema_registration,
};
use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{
    homewalk_operation, ArtifactVersion, EventEnvelope, EvidenceKind, EvidenceObject,
    EvidenceReference, HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkOperation,
    HomewalkReviewReceipt, HomewalkSourceVerification, HomewalkVerifiedImportRequest, PrivacyClass,
    RetentionClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_evidence::{EvidenceId, PrivacyClass as EvidencePrivacy, StableLocator};
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_hub::evidence::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation};
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionStore, IssuedCapability, LocalHomewalkContext, SourceRole,
};
use engram_hub::homewalk::consent::{CurrentConsentJournal, InstalledConsentAuthority};
use engram_hub::homewalk::native_installation::{
    NativeVerifierInstallation, RetainedNativeArtifact,
};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::setup;

pub fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-import.json"
    ))
    .unwrap()
}

pub fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

pub fn limits() -> NativeMaterialLimits {
    NativeMaterialLimits {
        max_input_bytes: 10 * 1_048_576,
        max_document_bytes: 1_048_576,
        max_corpus_bytes: 1_048_576,
        archive: NativeArchiveLimits {
            max_archive_bytes: 1_048_576,
            max_decoded_bytes: 1_048_576,
            max_members: 64,
        },
        tree: NativeTreeLimits {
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
    }
}

pub fn context(all: &Value) -> LocalHomewalkContext {
    LocalHomewalkContext::decode_profile(all["source_profile_utf8"].as_str().unwrap().as_bytes())
        .unwrap()
}

fn reference(value: &Value) -> ArtifactVersion {
    ArtifactVersion {
        name: value["name"].as_str().unwrap().into(),
        version: value["version"].as_str().unwrap().into(),
        content_hash: setup::unhex(value["content_sha256"].as_str().unwrap()),
    }
}

pub fn installation(all: &Value) -> NativeVerifierInstallation {
    installed(all, false)
}

pub fn aa9_installation(all: &Value) -> NativeVerifierInstallation {
    installed(all, true)
}

fn installed(all: &Value, aa9: bool) -> NativeVerifierInstallation {
    let retained = &all["installation"];
    let raw = retained["descriptor_utf8"].as_str().unwrap().as_bytes();
    let descriptor: Value = serde_json::from_slice(raw).unwrap();
    let constructor = if aa9 {
        NativeVerifierInstallation::from_aa9_retained
    } else {
        NativeVerifierInstallation::from_retained
    };
    constructor(
        RetainedNativeArtifact {
            reference: &reference(&retained["descriptor_reference"]),
            bytes: raw,
        },
        RetainedNativeArtifact {
            reference: &reference(&descriptor["verifier_artifact"]),
            bytes: &setup::unhex(retained["verifier_hex"].as_str().unwrap()),
        },
        RetainedNativeArtifact {
            reference: &reference(&descriptor["export_policy"]),
            bytes: &setup::unhex(retained["export_policy_hex"].as_str().unwrap()),
        },
        None,
        64 * 1_048_576,
    )
    .unwrap()
}

pub fn profile() -> WorldMemoryProfile {
    WorldMemoryProfile::decode_exact(
        include_bytes!("../../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap()
}

pub fn id(value: &Value) -> Uuid {
    Uuid::parse_str(value.as_str().unwrap()).unwrap()
}

pub fn key(actor: Uuid) -> SigningKey {
    // Public deterministic test seed, never participant credentials or provisioning.
    let mut digest = Sha256::new();
    digest.update(b"ENGRAM SYNTHETIC ADMISSION TEST KEY ONLY");
    digest.update(actor.as_bytes());
    SigningKey::from_bytes(&digest.finalize().into())
}

pub fn source_policy(all: &Value) -> SourceAdmissionPolicySnapshot {
    let mut policy = setup::source_policy(
        all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
        &all["consent"],
    );
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let rows = policy["sources"].as_array_mut().unwrap();
    for (role, registrations) in [
        ("capture", vec![evidence_object_schema_registration()]),
        (
            "model",
            vec![
                candidate_batch_schema_registration(),
                candidate_assessment_schema_registration(),
            ],
        ),
        ("bridge", vec![source_verification_schema_registration()]),
        ("human", vec![review_schema_registration()]),
    ] {
        let actor = id(&all["source_actors"][role]);
        let mut event_types: Vec<_> = registrations.iter().map(|r| r.event_type).collect();
        if role == "bridge" {
            if let Some(extra) = all.get("extra_bridge_event_types") {
                event_types.extend(
                    extra
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap()),
                );
            }
        }
        if role == "human" {
            if let Some(extra) = all.get("extra_human_event_types") {
                event_types.extend(
                    extra
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap()),
                );
            }
        }
        event_types.sort_unstable();
        let mut public_key = String::new();
        for byte in key(actor).verifying_key().as_bytes() {
            write!(public_key, "{byte:02x}").unwrap();
        }
        rows.push(json!({
            "tenant_id": id(&p["tenant_id"]).simple().to_string(), "site_id":id(&p["site_id"]).simple().to_string(), "source_actor_id": actor.simple().to_string(),
            "allowed_event_types":event_types, "keys":[{"public_key": public_key, "not_before":{"seconds":1_700_000_000_i64,"nanos":0},"not_after":{"seconds":1_900_000_000_i64,"nanos":0},"lifecycle":"ACTIVE"}]
        }));
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&policy).unwrap().into_boxed_slice())
        .unwrap()
}

fn golden(kind: &str) -> Vec<u8> {
    let values: Value = serde_json::from_str(include_str!(
        "../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    setup::unhex(
        values["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == kind && v["name"] == "golden")
            .unwrap()["wire_hex"]
            .as_str()
            .unwrap(),
    )
}

fn candidate_batch() -> HomewalkCandidateBatch {
    let values: Value = serde_json::from_str(include_str!(
        "../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
    ))
    .unwrap();
    let wire = setup::unhex(
        values["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "candidate_batch")
            .unwrap()["wire_hex"]
            .as_str()
            .unwrap(),
    );
    let Some(homewalk_operation::Body::CandidateBatch(batch)) =
        HomewalkOperation::decode(wire.as_slice()).unwrap().body
    else {
        panic!("candidate fixture")
    };
    batch
}

/// Every candidate, assessment and unresolved HUMAN review references the new
/// package and retained selected original member. No index-only AR promotion.
pub fn request_and_payloads(
    all: &Value,
) -> (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>) {
    let verification = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    let mut request = HomewalkVerifiedImportRequest::decode(golden("import").as_slice()).unwrap();
    let inner = request.import_request.as_mut().unwrap();
    inner
        .source_session_id
        .clone_from(&verification.source_session_id);
    inner
        .source_package_sha256
        .clone_from(&verification.archive_sha256);
    inner
        .source_manifest_sha256
        .clone_from(&verification.documents[1].exact_sha256);
    inner.imported_revision = verification.imported_revision;
    inner.source_evidence = verification
        .members
        .iter()
        .map(|member| member.source.clone().unwrap())
        .collect();
    inner.source_event_ids = verification
        .documents
        .iter()
        .map(|document| document.source.as_ref().unwrap().event_id.clone())
        .chain(
            verification
                .members
                .iter()
                .map(|member| member.source.as_ref().unwrap().event_id.clone()),
        )
        .chain([
            request.source_verification_event_id.clone(),
            request.candidate_batch_event_id.clone(),
        ])
        .chain(request.candidate_assessment_event_ids.iter().cloned())
        .collect();
    inner.source_event_ids.sort();
    inner.source_event_ids.dedup();
    let mut batch = candidate_batch();
    batch.source_session_id.clone_from(&inner.source_session_id);
    batch
        .source_package_sha256
        .clone_from(&inner.source_package_sha256);
    batch.imported_revision = inner.imported_revision;
    batch.candidates.truncate(1);
    batch.candidates[0]
        .source_evidence
        .clone_from(&inner.source_evidence);
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate = &batch.candidates[0];
    let candidate_hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    let mut assessment =
        HomewalkCandidateAssessment::decode(golden("assessment").as_slice()).unwrap();
    assessment
        .candidate_batch_event_id
        .clone_from(&request.candidate_batch_event_id);
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    assessment
        .external_candidate_id
        .clone_from(&candidate.external_candidate_id);
    let review = HomewalkReviewReceipt {
        contract_version: "engram.homewalk-review/v1".into(),
        source_session_id: inner.source_session_id.clone(),
        source_package_sha256: inner.source_package_sha256.clone(),
        imported_revision: inner.imported_revision,
        external_candidate_id: candidate.external_candidate_id.clone(),
        candidate_sha256: candidate_hash,
        reviewed_candidate_batch_sha256: batch_hash,
        source_evidence: candidate.source_evidence.clone(),
        decision: all
            .get("review_decision")
            .map_or(4, |v| i32::try_from(v.as_i64().unwrap()).unwrap()),
        ..Default::default()
    };
    let review_event_id = inner.review_receipt_event_ids[0].clone();
    (
        request.clone(),
        BTreeMap::from([
            (
                request.candidate_batch_event_id.clone(),
                batch.encode_to_vec(),
            ),
            (
                request.source_verification_event_id.clone(),
                setup::unhex(all["assertion_hex"].as_str().unwrap()),
            ),
            (
                request.candidate_assessment_event_ids[0].clone(),
                assessment.encode_to_vec(),
            ),
            (review_event_id, review.encode_to_vec()),
        ]),
    )
}

pub fn unsigned(
    all: &Value,
    actor: Uuid,
    event_id: &[u8],
    registration: EventSchemaRegistration<'_>,
    payload: Vec<u8>,
    evidence: Vec<EvidenceReference>,
) -> Vec<u8> {
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let mut event = EventEnvelope::decode(
        include_bytes!("../../../../tests/fixtures/golden_event.pb").as_slice(),
    )
    .unwrap();
    event.event_id = event_id.to_vec();
    event.tenant_id = id(&p["tenant_id"]).as_bytes().to_vec();
    event.site_id = id(&p["site_id"]).as_bytes().to_vec();
    event.source_actor_id = actor.as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.causal_parent_ids.clear();
    event.content_hash.clear();
    event.signature = None;
    event.observed_at = Some(prost_types::Timestamp {
        seconds: 1_767_225_600,
        nanos: 0,
    });
    event.recorded_at = event.observed_at;
    event.privacy_class = PrivacyClass::SensitivePersonal as i32;
    event.retention_class = RetentionClass::AuditRequired as i32;
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: payload,
    });
    event.evidence_refs = evidence;
    event.encode_to_vec()
}

pub fn signed(
    all: &Value,
    actor: Uuid,
    event_id: &[u8],
    registration: EventSchemaRegistration<'_>,
    payload: Vec<u8>,
    evidence: Vec<EvidenceReference>,
) -> Vec<u8> {
    let wire = unsigned(all, actor, event_id, registration, payload, evidence);
    let registrations = [registration];
    sign(
        &SchemaAdmission::new(&registrations)
            .unwrap()
            .decode(&wire)
            .unwrap(),
        &SigningKeyRecord::new(
            &key(actor),
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

pub struct Directory(pub PathBuf);
impl Directory {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("engram-native-import-fixture-{}", Uuid::now_v7()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[derive(Clone)]
pub struct DocumentPolicy {
    context: EvidenceAccessContext,
    entries: BTreeMap<[u8; 16], String>,
}
impl DocumentPolicy {
    /// Reconstruct the same explicit test policy from retained trusted configuration.
    /// This does not admit sources, create a catalog or authorize other members.
    pub fn from_retained_manifest(raw: &[u8]) -> Self {
        let manifest: Value = serde_json::from_slice(raw).unwrap();
        Self {
            context: EvidenceAccessContext::new(
                *id(&manifest["tenant_id"]).as_bytes(),
                *id(&manifest["site_id"]).as_bytes(),
                *id(&manifest["actor_id"]).as_bytes(),
                manifest["purpose"].as_str().unwrap(),
            )
            .unwrap(),
            entries: manifest["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| {
                    (
                        *id(&entry["evidence_id"]).as_bytes(),
                        entry["relative_path"].as_str().unwrap().into(),
                    )
                })
                .collect(),
        }
    }
}
impl EvidenceAccessPolicy for DocumentPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        context == &self.context
            && operation == EvidenceOperation::OpenEventReference
            && self.entries.contains_key(evidence.as_bytes())
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: EvidencePrivacy,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && privacy == EvidencePrivacy::SensitivePersonal
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && matches!(locator, StableLocator::Local(local) if local.root_id() == "native-import-fixture" && self.entries.get(evidence.as_bytes()).is_some_and(|p|p == local.relative_path()))
    }
}

pub struct Prepared {
    pub store: HomewalkAdmissionStore<'static>,
    pub journal: CurrentConsentJournal,
    pub grants: Vec<IssuedCapability>,
    pub request: HomewalkVerifiedImportRequest,
    pub directory: Directory,
    pub document_manifest: Vec<u8>,
    pub document_policy: DocumentPolicy,
}

pub async fn reopen(all: &Value) -> HomewalkAdmissionStore<'static> {
    HomewalkAdmissionStore::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        context(all),
        source_schema_registrations(),
        source_policy(all),
    )
    .await
    .unwrap()
}

/// Admit the exact signed withdrawal corpus, without yet applying withdrawal.
pub async fn withdrawal_receiver(all: &Value) -> CurrentConsentJournal {
    let raw = all["authority_profile_utf8"].as_str().unwrap().as_bytes();
    withdrawal_receiver_with_authority(all, InstalledConsentAuthority::decode(raw).unwrap()).await
}

pub async fn aa9_withdrawal_receiver(all: &Value) -> CurrentConsentJournal {
    let raw = all["authority_profile_utf8"].as_str().unwrap().as_bytes();
    withdrawal_receiver_with_authority(all, InstalledConsentAuthority::decode_aa9(raw).unwrap())
        .await
}

async fn withdrawal_receiver_with_authority(
    all: &Value,
    authority: InstalledConsentAuthority,
) -> CurrentConsentJournal {
    let raw = all["authority_profile_utf8"].as_str().unwrap().as_bytes();
    let p: Value = serde_json::from_slice(raw).unwrap();
    let update: Value =
        serde_json::from_str(all["consent"]["append_utf8"].as_str().unwrap()).unwrap();
    let registrations = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
        SiteEventContext::new(
            id(&p["tenant_id"]),
            id(&p["site_id"]),
            id(&p["receiver_actor_id"]),
            p["source_purpose"].as_str().unwrap(),
        )
        .unwrap(),
        &registrations,
        source_policy(all),
    )
    .await
    .unwrap();
    let exact = setup::signed_source(
        &p,
        &all["consent"],
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    );
    let receipt = ledger
        .append_local_candidate_batch(&[&exact])
        .await
        .unwrap();
    assert!(matches!(
        receipt.results[0].disposition,
        EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
    ));
    CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        authority,
    )
    .await
    .unwrap()
}

pub struct PausedDocumentPolicy {
    pub inner: DocumentPolicy,
    pub reached: std::sync::Arc<tokio::sync::Notify>,
    pub release: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
    pub paused: std::sync::atomic::AtomicBool,
}

/// An externally owned policy allows the final read, then withdraws future use.
pub struct FinalReadRevocationPolicy {
    pub inner: DocumentPolicy,
    pub revoked: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub selected_checks: std::sync::atomic::AtomicUsize,
}

pub struct CountingDocumentPolicy {
    pub inner: DocumentPolicy,
    pub lookups: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl EvidenceAccessPolicy for CountingDocumentPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.lookups
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner
            .authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: EvidencePrivacy,
    ) -> bool {
        self.inner.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.inner
            .authorize_source(context, operation, evidence, locator)
    }
}

impl EvidenceAccessPolicy for FinalReadRevocationPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        !self.revoked.load(std::sync::atomic::Ordering::SeqCst)
            && self
                .inner
                .authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: EvidencePrivacy,
    ) -> bool {
        !self.revoked.load(std::sync::atomic::Ordering::SeqCst)
            && self.inner.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        if self.revoked.load(std::sync::atomic::Ordering::SeqCst)
            || !self
                .inner
                .authorize_source(context, operation, evidence, locator)
        {
            return false;
        }
        if matches!(locator,StableLocator::Local(local) if local.relative_path() == "document-10.bin")
            && self
                .selected_checks
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                == 1
        {
            // The reader calls this boundary before and after original-byte I/O.
            // This invocation approves the post-read check; later use is revoked.
            self.revoked
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        true
    }
}

impl EvidenceAccessPolicy for PausedDocumentPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.inner
            .authorize_catalog_lookup(context, operation, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        privacy: EvidencePrivacy,
    ) -> bool {
        self.inner.authorize(context, operation, evidence, privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        if !self
            .inner
            .authorize_source(context, operation, evidence, locator)
        {
            return false;
        }
        if !self.paused.swap(true, std::sync::atomic::Ordering::SeqCst) {
            self.reached.notify_one();
            return self
                .release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10))
                .is_ok();
        }
        true
    }
}

pub async fn prepare(all: &Value) -> Prepared {
    prepare_with_member_reference(all, None).await
}

pub async fn prepare_with_member_reference(
    all: &Value,
    member_reference: Option<EvidenceReference>,
) -> Prepared {
    prepare_explicit_inputs(all, member_reference, request_and_payloads(all)).await
}

/// Explicit additive fixture inputs; the original prepare defaults are unchanged.
pub async fn prepare_explicit_inputs(
    all: &Value,
    member_reference: Option<EvidenceReference>,
    (request, payloads): (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>),
) -> Prepared {
    Box::pin(prepare_inputs(
        all,
        member_reference,
        (request, payloads),
        false,
    ))
    .await
}

/// Synthetic material-only fixture. No MODEL or HUMAN payload is admitted.
pub async fn prepare_source_inputs(all: &Value) -> Prepared {
    prepare_source_inputs_with_reference(all, None).await
}

pub async fn prepare_source_inputs_with_reference(
    all: &Value,
    reference: Option<EvidenceReference>,
) -> Prepared {
    let (request, mut payloads) = request_and_payloads(all);
    payloads.retain(|id, _| *id == request.source_verification_event_id);
    Box::pin(prepare_inputs(all, reference, (request, payloads), true)).await
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered real source, consent and catalog owners for independent profile fixtures"
)]
async fn prepare_inputs(
    all: &Value,
    member_reference: Option<EvidenceReference>,
    (request, payloads): (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>),
    source_only: bool,
) -> Prepared {
    let authority_wire = all["authority_profile_utf8"].as_str().unwrap().as_bytes();
    let mut journal = if source_only {
        setup::receiver_with_installed_authority(
            authority_wire,
            &all["consent"],
            source_policy(all),
            match serde_json::from_slice::<Value>(authority_wire).unwrap()["contract_version"]
                .as_str()
                .unwrap()
            {
                "engram.current-consent-authority/v2" => {
                    InstalledConsentAuthority::decode_aa9(authority_wire)
                }
                "engram.current-consent-authority/v3" => {
                    InstalledConsentAuthority::decode_app(authority_wire)
                }
                "engram.current-consent-authority/v4" => {
                    InstalledConsentAuthority::decode_app_2271d48(authority_wire)
                }
                _ => panic!("unexpected synthetic source authority"),
            }
            .unwrap(),
        )
        .await
    } else {
        setup::receiver_with_policy(authority_wire, &all["consent"], source_policy(all)).await
    };
    let consent = &all["consent"];
    let head = journal
        .enroll(
            consent["enrollment_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(consent["enrollment_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(head.revision(), 1);
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    for (role, actor_type) in [
        ("capture", "ADAPTER"),
        ("model", "MODEL"),
        ("bridge", "SERVICE"),
        ("human", "HUMAN"),
    ] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture']) ON CONFLICT DO NOTHING", &[&id(&p["tenant_id"]),&id(&p["site_id"]),&id(&all["source_actors"][role]),&actor_type]).await.unwrap();
    }
    let mut store = reopen(all).await;
    let mut grants = Vec::new();
    for (name, role, kind) in [
        ("capture", SourceRole::Capture, CapabilityKind::Import),
        ("model", SourceRole::Model, CapabilityKind::Import),
        ("bridge", SourceRole::Bridge, CapabilityKind::Import),
        ("human", SourceRole::Human, CapabilityKind::Review),
    ] {
        grants.push(
            store
                .issue(
                    id(&all["source_actors"][name]),
                    role,
                    kind,
                    Duration::from_mins(30),
                )
                .await
                .unwrap(),
        );
    }
    let assertion = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    let directory = Directory::new();
    let entries = admit_documents(
        all,
        &p,
        &mut store,
        &grants[0],
        &assertion,
        &directory,
        member_reference,
    )
    .await;
    if source_only {
        admit_versioned_source(
            all,
            &grants[2],
            &request.source_verification_event_id,
            &payloads[&request.source_verification_event_id],
        )
        .await;
    } else {
        admit_payloads(all, &mut store, &grants, &request, &payloads).await;
    }
    let document_manifest = serde_json::to_vec(&json!({"profile":"engram.local-native-documents/v1","root_id":"native-import-fixture","tenant_id":p["tenant_id"],"site_id":p["site_id"],"actor_id":p["operator_actor_id"],"purpose":"fixture","maximum_document_bytes":1_048_576,"entries":entries.iter().map(|(id,path)|json!({"evidence_id":Uuid::from_bytes(*id).to_string(),"relative_path":path})).collect::<Vec<_>>()})).unwrap();
    let document_policy = DocumentPolicy {
        context: EvidenceAccessContext::new(
            *id(&p["tenant_id"]).as_bytes(),
            *id(&p["site_id"]).as_bytes(),
            *id(&p["operator_actor_id"]).as_bytes(),
            "fixture",
        )
        .unwrap(),
        entries,
    };
    Prepared {
        store,
        journal,
        grants,
        request,
        directory,
        document_manifest,
        document_policy,
    }
}

async fn admit_versioned_source(
    all: &Value,
    grant: &IssuedCapability,
    assertion_id: &[u8],
    payload: &[u8],
) {
    let profile = HomewalkSourceVerification::decode(payload)
        .unwrap()
        .native_profile;
    let current = profile == "homewalk-2271d48-app-verification/v1";
    let app = profile == "homewalk-8f16d1b-app-verification/v1";
    let registration = if current {
        engram_core::homewalk_admission::app_2271d48_source_verification_schema_registrations()[0]
    } else if app {
        engram_core::homewalk_admission::app_source_verification_schema_registrations()[0]
    } else {
        engram_core::homewalk_admission::aa9_source_verification_schema_registrations()[0]
    };
    let wire = signed(
        all,
        id(&all["source_actors"]["bridge"]),
        assertion_id,
        registration,
        payload.to_vec(),
        vec![],
    );
    let receipt = if current {
        engram_hub::homewalk::admission::AppSourceAdmissionStore::open_local_2271d48_candidate(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            context(all),
            source_policy(all),
        )
        .await
        .unwrap()
        .append_source_verification(grant.secret(), &wire)
        .await
        .unwrap()
    } else if app {
        engram_hub::homewalk::admission::AppSourceAdmissionStore::open_local_candidate(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            context(all),
            source_policy(all),
        )
        .await
        .unwrap()
        .append_source_verification(grant.secret(), &wire)
        .await
        .unwrap()
    } else {
        engram_hub::homewalk::admission::Aa9SourceAdmissionStore::open_local_candidate(
            &std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap(),
            context(all),
            source_policy(all),
        )
        .await
        .unwrap()
        .append_source_verification(grant.secret(), &wire)
        .await
        .unwrap()
    };
    assert!(matches!(
        receipt.disposition,
        EventAppendDisposition::Accepted(_)
    ));
}

async fn admit_documents(
    all: &Value,
    p: &Value,
    store: &mut HomewalkAdmissionStore<'_>,
    grant: &IssuedCapability,
    assertion: &HomewalkSourceVerification,
    directory: &Directory,
    member_reference: Option<EvidenceReference>,
) -> BTreeMap<[u8; 16], String> {
    let mut entries = BTreeMap::new();
    let mut documents: Vec<_> = assertion
        .documents
        .iter()
        .enumerate()
        .map(|(i, d)| {
            (
                d.source.as_ref().unwrap().clone(),
                bytes(&all["material"]["documents"][i]["base64"]),
            )
        })
        .collect();
    documents.extend(assertion.members.iter().map(|member| {
        (
            member.source.as_ref().unwrap().clone(),
            bytes(&all["selected_member_base64"]),
        )
    }));
    for (index, (selection, content)) in documents.iter().enumerate() {
        let mcap = index >= assertion.documents.len() && member_reference.is_some();
        let evidence_id = Uuid::from_slice(&selection.event_id).unwrap();
        let path = format!("document-{index}.bin");
        std::fs::write(directory.0.join(&path), content).unwrap();
        entries.insert(*evidence_id.as_bytes(), path);
        let object = EvidenceObject {
            evidence_id: evidence_id.as_bytes().to_vec(),
            site_id: id(&p["site_id"]).as_bytes().to_vec(),
            source_actor_id: id(&all["source_actors"]["capture"]).as_bytes().to_vec(),
            kind: if mcap {
                EvidenceKind::Mcap
            } else {
                EvidenceKind::Document
            } as i32,
            uri: format!("fixture-native:{evidence_id}"),
            mime_type: if mcap {
                "application/x-mcap"
            } else {
                "application/octet-stream"
            }
            .into(),
            byte_size: content.len() as u64,
            sha256: Sha256::digest(content).to_vec(),
            created_at: Some(prost_types::Timestamp {
                seconds: 1_767_225_600,
                nanos: 0,
            }),
            privacy_class: PrivacyClass::SensitivePersonal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let wire = signed(
            all,
            id(&all["source_actors"]["capture"]),
            &selection.event_id,
            evidence_object_schema_registration(),
            object.encode_to_vec(),
            vec![EvidenceReference {
                evidence_id: evidence_id.as_bytes().to_vec(),
                ..if mcap {
                    selected_member_reference(all, evidence_id, member_reference.clone().unwrap())
                } else {
                    EvidenceReference::default()
                }
            }],
        );
        let result = store
            .append_source(grant.secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap();
        assert!(
            matches!(
                result.disposition,
                EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
            ),
            "{:?}",
            result.disposition
        );
    }
    entries
}

fn selected_member_reference(
    all: &Value,
    event: Uuid,
    mut reference: EvidenceReference,
) -> EvidenceReference {
    if let Some(frame) = all
        .get("selected_frames")
        .and_then(|v| v.get(event.to_string()))
    {
        let frame = frame.as_u64().unwrap();
        reference.frame_start = Some(frame);
        reference.frame_end = Some(frame + 1);
    }
    reference
}

pub async fn admit_payloads(
    all: &Value,
    store: &mut HomewalkAdmissionStore<'_>,
    grants: &[IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let inner = request.import_request.as_ref().unwrap();
    for (event_id, payload) in payloads {
        let (name, grant, registration, kind) = if event_id == &request.candidate_batch_event_id {
            (
                "model",
                1,
                candidate_batch_schema_registration(),
                CapabilityKind::Import,
            )
        } else if event_id == &request.source_verification_event_id {
            (
                "bridge",
                2,
                source_verification_schema_registration(),
                CapabilityKind::Import,
            )
        } else if inner.review_receipt_event_ids.contains(event_id) {
            (
                "human",
                3,
                review_schema_registration(),
                CapabilityKind::Review,
            )
        } else {
            (
                "model",
                1,
                candidate_assessment_schema_registration(),
                CapabilityKind::Import,
            )
        };
        let wire = signed(
            all,
            id(&all["source_actors"][name]),
            event_id,
            registration,
            payload.clone(),
            vec![],
        );
        let result = store
            .append_source(grants[grant].secret(), kind, &wire)
            .await
            .unwrap();
        assert!(
            matches!(
                result.disposition,
                EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
            ),
            "{:?}",
            result.disposition
        );
    }
}
