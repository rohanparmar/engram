//! Closed source-native JSON records. No public construction or deserialization.
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CorpusWire {
    pub contract_version: String,
    pub participants: Vec<ParticipantWire>,
    pub consents: Vec<ConsentWire>,
    pub revocations: Vec<RevocationWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AliasWire {
    pub alias_sha256: String,
    pub scope: String,
    pub source: String,
    pub value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ParticipantWire {
    pub alias: AliasWire,
    pub applicability: String,
    pub consent_inference_prohibited: bool,
    pub consent_requirement: String,
    pub created_at_utc: String,
    pub degraded_state: Value,
    pub parent_lineage_sha256: Vec<String>,
    pub participant_id: String,
    pub participant_record_sha256: String,
    pub participant_record_version: String,
    pub privacy_label: String,
    pub role: String,
    pub schema_version: String,
    pub session_id: String,
    pub site_id: String,
    pub tenant_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AuthorityWire {
    pub asserted_at_utc: String,
    pub assertion_type: String,
    pub attestation_method: String,
    pub authority_id: String,
    pub basis: String,
    pub evidence_sha256: String,
    pub verification_receipt_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RetentionWire {
    pub action: String,
    pub expires_at_utc: String,
    pub policy_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ZoneWire {
    pub decision: String,
    pub reason: String,
    pub zone_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ConsentWire {
    pub allowed_purposes: Vec<String>,
    pub applicability: String,
    pub authority: AuthorityWire,
    pub consent_id: String,
    pub consent_record_sha256: String,
    pub consent_record_version: String,
    pub created_at_utc: String,
    pub degraded_state: Value,
    pub effective_at_utc: String,
    pub expires_at_utc: String,
    pub operation_receipt_sha256: String,
    pub parent_lineage_sha256: Vec<String>,
    pub participant_id: String,
    pub participant_record_sha256: String,
    pub privacy_label: String,
    pub recording_modalities: Vec<String>,
    pub retention: RetentionWire,
    pub schema_version: String,
    pub sensitive_zone_rules: Vec<ZoneWire>,
    pub session_id: String,
    pub site_id: String,
    pub state: String,
    pub tenant_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AuditWire {
    pub event_sha256: String,
    pub mode: String,
    pub new_audit_head_sha256: String,
    pub prior_audit_head_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeletionWire {
    pub deletion_request_id: String,
    pub request_receipt_sha256: String,
    pub requested_at_utc: String,
    pub scope: String,
    pub state: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RevocationWire {
    pub applicability: String,
    pub audit: AuditWire,
    pub authority: AuthorityWire,
    pub block_operations: Vec<String>,
    pub consent_id: String,
    pub consent_record_sha256: String,
    pub created_at_utc: String,
    pub degraded_state: Value,
    pub deletion_workflow: DeletionWire,
    pub effective_at_utc: String,
    pub effective_session_time_ns: Value,
    pub operation_receipt_sha256: String,
    pub parent_lineage_sha256: Vec<String>,
    pub participant_id: String,
    pub privacy_label: String,
    pub reason: String,
    pub revocation_id: String,
    pub revocation_record_sha256: String,
    pub revocation_record_version: String,
    pub revoked_purposes: Vec<String>,
    pub schema_version: String,
    pub scope: String,
    pub session_id: String,
    pub site_id: String,
    pub tenant_id: String,
}
