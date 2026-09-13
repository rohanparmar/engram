//! Closed v2 inputs; no v1 field set or native consent schema is widened.

use super::super::wire::{
    CoverageAgreement, EnrollmentCommand, Key, ParticipantAuthority, Source, UseMapping,
};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct EnrollmentInput {
    pub contract_version: String,
    pub enrollment_id: String,
    pub native_tenant_id: String,
    pub native_site_id: String,
    pub native_session_id: String,
    pub imported_revision: u64,
    pub manifest_sha256: String,
    pub corpus: Source,
    pub historical_corpus: Source,
    pub coverage: Source,
    pub participant_authorities: Vec<ParticipantAuthority>,
    pub use_mappings: Vec<UseMapping>,
    pub retention_policy_id: String,
    pub deletion_policy_sha256: String,
}

impl EnrollmentInput {
    pub(super) fn into_command(self) -> EnrollmentCommand {
        EnrollmentCommand {
            contract_version: self.contract_version,
            enrollment_id: self.enrollment_id,
            native_tenant_id: self.native_tenant_id,
            native_site_id: self.native_site_id,
            native_session_id: self.native_session_id,
            imported_revision: self.imported_revision,
            manifest_sha256: self.manifest_sha256,
            corpus: self.corpus,
            coverage: self.coverage,
            participant_authorities: self.participant_authorities,
            use_mappings: self.use_mappings,
            retention_policy_id: self.retention_policy_id,
            deletion_policy_sha256: self.deletion_policy_sha256,
            historical_corpus: Some(self.historical_corpus),
            current_grants: Vec::new(),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct CurrentGrant {
    pub participant_id: String,
    pub consent_id: String,
    pub consent_record_sha256: String,
    pub attestation_sha256: String,
    pub delegation_sha256: String,
}

pub(in super::super) struct CoverageBinding {
    pub authority_profile_sha256: String,
    pub historical_corpus_sha256: String,
    pub current_grants: Vec<CurrentGrant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CoverageInput {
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
    pub authority_profile_sha256: String,
    pub historical_corpus_sha256: String,
    pub current_grants: Vec<CurrentGrant>,
}

impl CoverageInput {
    pub(super) fn into_agreement(self) -> CoverageAgreement {
        CoverageAgreement {
            contract_version: self.contract_version,
            coverage_protocol: self.coverage_protocol,
            enrollment_id: self.enrollment_id,
            tenant_id: self.tenant_id,
            site_id: self.site_id,
            receiver_actor_id: self.receiver_actor_id,
            enrollment_actor_id: self.enrollment_actor_id,
            native_tenant_id: self.native_tenant_id,
            native_site_id: self.native_site_id,
            native_session_id: self.native_session_id,
            imported_revision: self.imported_revision,
            manifest_sha256: self.manifest_sha256,
            baseline_corpus_sha256: self.baseline_corpus_sha256,
            participant_ids: self.participant_ids,
            use_mappings: self.use_mappings,
            retention_policy_id: self.retention_policy_id,
            deletion_policy_sha256: self.deletion_policy_sha256,
            training_permission: self.training_permission,
            historical: Some(CoverageBinding {
                authority_profile_sha256: self.authority_profile_sha256,
                historical_corpus_sha256: self.historical_corpus_sha256,
                current_grants: self.current_grants,
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Attestation {
    pub contract_version: String,
    pub authority_profile_sha256: String,
    pub enrollment_id: String,
    pub imported_revision: u64,
    pub manifest_sha256: String,
    pub historical_corpus_sha256: String,
    pub controller_key: Key,
    pub use_mappings: Vec<UseMapping>,
    pub deletion_policy_sha256: String,
    pub training_permission: String,
    pub assertions: Vec<String>,
    pub current_grant_intent: GrantIntent,
}

// Complete native semantic projection excluding precisely the four proof/hash
// fields that would make signing circular. Full native validation still owns G.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GrantIntent {
    pub allowed_purposes: Vec<String>,
    pub applicability: String,
    pub authority: IntentAuthority,
    pub consent_id: String,
    pub consent_record_version: String,
    pub created_at_utc: String,
    pub degraded_state: (),
    pub effective_at_utc: String,
    pub expires_at_utc: String,
    pub parent_lineage_sha256: Vec<String>,
    pub participant_id: String,
    pub participant_record_sha256: String,
    pub privacy_label: String,
    pub recording_modalities: Vec<String>,
    pub retention: Retention,
    pub schema_version: String,
    pub sensitive_zone_rules: Vec<SensitiveZoneRule>,
    pub session_id: String,
    pub site_id: String,
    pub state: String,
    pub tenant_id: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IntentAuthority {
    pub asserted_at_utc: String,
    pub assertion_type: String,
    pub attestation_method: String,
    pub authority_id: String,
    pub basis: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Retention {
    pub action: String,
    pub expires_at_utc: String,
    pub policy_id: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SensitiveZoneRule {
    pub decision: String,
    pub reason: String,
    pub zone_id: String,
}
