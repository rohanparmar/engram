//! Closed receiver-owned contracts, distinct from source-native record schemas.

use serde::Deserialize;

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Key {
    pub actor_id: String,
    pub public_key_hex: String,
    pub not_before_utc: String,
    pub not_after_utc: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profile {
    pub contract_version: String,
    pub native_revision: String,
    pub tenant_id: String,
    pub site_id: String,
    pub receiver_actor_id: String,
    pub source_purpose: String,
    pub maximum_corpus_bytes: usize,
    pub enrollment_key: Key,
    pub verifier_key: Key,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub event_id: String,
    pub evidence_id: String,
    pub bytes_base64: String,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct UseMapping {
    pub engram_purpose: String,
    pub operation: String,
    pub native_purpose: String,
    pub zone_id: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ParticipantAuthority {
    pub participant_id: String,
    pub authority_id: String,
    pub basis: String,
    pub attestation_method: String,
    pub key: Key,
    pub attestation: Source,
    pub verification: Source,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EnrollmentCommand {
    pub contract_version: String,
    pub enrollment_id: String,
    pub native_tenant_id: String,
    pub native_site_id: String,
    pub native_session_id: String,
    pub imported_revision: u64,
    pub manifest_sha256: String,
    pub corpus: Source,
    pub coverage: Source,
    pub participant_authorities: Vec<ParticipantAuthority>,
    pub use_mappings: Vec<UseMapping>,
    pub retention_policy_id: String,
    pub deletion_policy_sha256: String,
    // Owner-normalized v2 fields; never accepted by the closed v1 decoder.
    #[serde(skip)]
    pub historical_corpus: Option<Source>,
    #[serde(skip)]
    pub current_grants: Vec<super::historical::wire::CurrentGrant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CoverageAgreement {
    pub contract_version: String,
    pub coverage_protocol: String,
    pub enrollment_id: String,
    pub tenant_id: String,
    pub site_id: String,
    pub receiver_actor_id: String,
    pub enrollment_actor_id: String,
    pub native_tenant_id: String,
    pub native_site_id: String,
    pub native_session_id: String,
    pub imported_revision: u64,
    pub manifest_sha256: String,
    pub baseline_corpus_sha256: String,
    pub participant_ids: Vec<String>,
    pub use_mappings: Vec<UseMapping>,
    pub retention_policy_id: String,
    pub deletion_policy_sha256: String,
    pub training_permission: String,
    #[serde(skip)]
    pub historical: Option<super::historical::wire::CoverageBinding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Delegation {
    pub contract_version: String,
    pub enrollment_id: String,
    pub native_tenant_id: String,
    pub native_site_id: String,
    pub native_session_id: String,
    pub participant_id: String,
    pub authority_id: String,
    pub basis: String,
    pub attestation_method: String,
    pub attestation_sha256: String,
    pub signer_actor_id: String,
    pub signer_public_key_hex: String,
    pub assertions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Update {
    pub contract_version: String,
    pub enrollment_id: String,
    pub request_id: String,
    pub expected_revision: u64,
    pub expected_head_sha256: String,
    pub signer_actor_id: String,
    pub corpus: Source,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Suspension {
    pub contract_version: String,
    pub enrollment_id: String,
    pub request_id: String,
    pub expected_revision: u64,
    pub expected_head_sha256: String,
    pub reason: SuspensionReason,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum SuspensionReason {
    AuthorityWithdrawn,
    CoverageInterrupted,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ManifestBinding {
    pub contract_version: String,
    pub enrollment_id: String,
    pub request_id: String,
    pub expected_revision: u64,
    pub expected_head_sha256: String,
    pub imported_revision: u64,
    pub manifest_sha256: String,
    pub historical_corpus: Source,
}
