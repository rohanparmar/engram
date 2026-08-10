use std::error::Error;
use std::fmt;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::{Uuid, Variant};

use super::{
    fold_assessments, projection_cursor, revision_zero_evidence_order, ProcedureAssessmentRecord,
    ProcedureOperatorProjection, ProcedureOperatorTermination, ProjectionCursor,
    MAX_PROJECTION_REVISION,
};

const ACCESS_RECEIPT_SCHEMA_VERSION: u8 = 1;
const HISTORY_CURSOR_SCHEMA_VERSION: u8 = 1;
const HISTORY_PAGE_SIZE: usize = 25;
const HISTORY_CURSOR_TTL_SECONDS: i64 = 15 * 60;
const HISTORY_CURSOR_MAX_BYTES: usize = 2_048;
const MINIMUM_SECRET_BYTES: usize = 32;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentScope {
    pub(crate) tenant_id: Uuid,
    pub(crate) site_id: Uuid,
    pub(crate) actor_id: Uuid,
    pub(crate) purpose: String,
}

impl AssessmentScope {
    pub(crate) fn new(
        tenant_id: Uuid,
        site_id: Uuid,
        actor_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, WorkspaceError> {
        let purpose = purpose.into();
        if !valid_uuid_v7(tenant_id)
            || !valid_uuid_v7(site_id)
            || !valid_uuid_v7(actor_id)
            || !valid_text(&purpose)
        {
            return Err(WorkspaceError::InvalidConfiguration);
        }
        Ok(Self {
            tenant_id,
            site_id,
            actor_id,
            purpose,
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AssessmentAccessOperation {
    Append,
    ReadLatest,
    ReadHistory,
    ReadEvidenceProvenance,
}

/// Server-built credential input. It deliberately has no serialization or debug
/// implementation so the presented bearer token cannot enter response or log JSON.
pub(crate) struct AssessmentAccessAttempt<'a> {
    scope: AssessmentScope,
    operation: AssessmentAccessOperation,
    execution_id: Uuid,
    token: &'a str,
    evaluated_at: DateTime<Utc>,
}

impl<'a> AssessmentAccessAttempt<'a> {
    pub(crate) fn new(
        scope: AssessmentScope,
        operation: AssessmentAccessOperation,
        execution_id: Uuid,
        token: &'a str,
        evaluated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            scope,
            operation,
            execution_id,
            token,
            evaluated_at,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WorkspaceError {
    AccessDenied,
    GateMismatch,
    InvalidConfiguration,
    InvalidAccessRecord,
    InvalidHistory,
    CursorRejected,
    EvidenceReferenceNotFound,
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::AccessDenied => "procedure assessment access denied",
            Self::GateMismatch => "procedure assessment append gate mismatch",
            Self::InvalidConfiguration => "invalid procedure assessment workspace configuration",
            Self::InvalidAccessRecord => "invalid procedure assessment access record",
            Self::InvalidHistory => "invalid procedure assessment history",
            Self::CursorRejected => "procedure assessment history cursor rejected",
            Self::EvidenceReferenceNotFound => {
                "procedure assessment evidence reference is absent from revision zero"
            }
        })
    }
}

impl Error for WorkspaceError {}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum AssessmentAccessDecision {
    Allowed,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum DraftAccessMechanism {
    DraftLocalCapabilityV1,
}

/// The persisted Draft receipt is intentionally flat and explicitly records that
/// accepted Engram Authority was not evaluated.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentAccessReceipt {
    pub(crate) schema_version: u8,
    pub(crate) decision: AssessmentAccessDecision,
    pub(crate) mechanism: DraftAccessMechanism,
    pub(crate) tenant_id: Uuid,
    pub(crate) site_id: Uuid,
    pub(crate) actor_id: Uuid,
    pub(crate) purpose: String,
    pub(crate) operation: AssessmentAccessOperation,
    pub(crate) execution_id: Uuid,
    pub(crate) policy_version: String,
    pub(crate) evaluated_at: DateTime<Utc>,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) configuration_hash: String,
    pub(crate) authority_evaluated: bool,
    pub(crate) assessment_gate_hash: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentAccessRecord {
    pub(crate) receipt: AssessmentAccessReceipt,
    pub(crate) receipt_hash: String,
}

impl AssessmentAccessRecord {
    pub(crate) fn new(receipt: AssessmentAccessReceipt) -> Result<Self, WorkspaceError> {
        validate_receipt(&receipt)?;
        let receipt_hash = receipt_hash(&receipt)?;
        Ok(Self {
            receipt,
            receipt_hash,
        })
    }

    pub(crate) fn from_stored(
        receipt: AssessmentAccessReceipt,
        receipt_hash: String,
    ) -> Result<Self, WorkspaceError> {
        validate_receipt(&receipt)?;
        if !valid_hash(&receipt_hash) || receipt_hash != self::receipt_hash(&receipt)? {
            return Err(WorkspaceError::InvalidAccessRecord);
        }
        Ok(Self {
            receipt,
            receipt_hash,
        })
    }
}

pub(crate) fn validate_access_record_binding(
    permit: &AssessmentPermit,
    revision_zero: &ProcedureOperatorProjection,
    assessment: &ProcedureAssessmentRecord,
    record: Option<&AssessmentAccessRecord>,
) -> Result<AssessmentAccessRecordStatus, WorkspaceError> {
    let Some(record) = record else {
        return Ok(AssessmentAccessRecordStatus::Legacy);
    };
    validate_receipt(&record.receipt)?;
    if record.receipt_hash != receipt_hash(&record.receipt)?
        || record.receipt.tenant_id != permit.scope.tenant_id
        || record.receipt.site_id != permit.scope.site_id
        || record.receipt.actor_id != assessment.actor_id
        || record.receipt.purpose != permit.scope.purpose
        || record.receipt.execution_id != permit.execution_id
        || record.receipt.execution_id != assessment.execution_id
        || record.receipt.operation != AssessmentAccessOperation::Append
    {
        return Err(WorkspaceError::InvalidAccessRecord);
    }
    let receipt_scope = AssessmentScope {
        tenant_id: record.receipt.tenant_id,
        site_id: record.receipt.site_id,
        actor_id: record.receipt.actor_id,
        purpose: record.receipt.purpose.clone(),
    };
    let expected_gate_hash = append_gate_hash(
        &receipt_scope,
        record.receipt.execution_id,
        &record.receipt.policy_version,
        &record.receipt.configuration_hash,
        &assessment.based_on,
        revision_zero,
    )
    .map_err(|_| WorkspaceError::InvalidAccessRecord)?;
    if record.receipt.assessment_gate_hash != expected_gate_hash {
        return Err(WorkspaceError::InvalidAccessRecord);
    }
    Ok(AssessmentAccessRecordStatus::Validated)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AssessmentAccessRecordStatus {
    Validated,
    Legacy,
}

/// An authorization result contains no presented secret and is not serializable.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AssessmentPermit {
    scope: AssessmentScope,
    operation: AssessmentAccessOperation,
    execution_id: Uuid,
    policy_version: String,
    evaluated_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    configuration_hash: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentAppendGate {
    pub(crate) assessment_gate_hash: String,
    pub(crate) actor_id: Uuid,
    pub(crate) mechanism: DraftAccessMechanism,
    pub(crate) policy_version: String,
    pub(crate) configuration_hash: String,
    pub(crate) expires_at: DateTime<Utc>,
    pub(crate) authority_evaluated: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct AssessmentHistoryCursor(pub(crate) String);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssessmentHistoryPage {
    pub(crate) records: Vec<ProcedureAssessmentRecord>,
    pub(crate) snapshot: ProjectionCursor,
    pub(crate) next_cursor: Option<AssessmentHistoryCursor>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum EvidenceReferenceStatus {
    ReceiptOnly,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub(crate) enum EvidenceReferenceOrigin {
    Effect { sequence: u32 },
    SafeStop,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EvidenceReferenceProvenance {
    pub(crate) evidence_ref: String,
    pub(crate) status: EvidenceReferenceStatus,
    pub(crate) origins: Vec<EvidenceReferenceOrigin>,
    pub(crate) assessment_reuse_count: u64,
    pub(crate) latest_reuse_revision: Option<u64>,
}

#[derive(Clone)]
enum DraftAssessmentGate {
    DenyAll,
    LocalCapability(LocalCapability),
}

#[derive(Clone)]
struct LocalCapability {
    scope: AssessmentScope,
    policy_version: String,
    token_hash: [u8; 32],
    expires_at: DateTime<Utc>,
    configuration_hash: String,
}

pub(crate) struct AssessmentWorkspace {
    gate: DraftAssessmentGate,
    cursor_key: [u8; 32],
}

impl AssessmentWorkspace {
    pub(crate) const fn deny_all(cursor_key: [u8; 32]) -> Self {
        Self {
            gate: DraftAssessmentGate::DenyAll,
            cursor_key,
        }
    }

    pub(crate) fn local_capability(
        scope: AssessmentScope,
        policy_version: impl Into<String>,
        token: &str,
        expires_at: DateTime<Utc>,
        cursor_key: [u8; 32],
    ) -> Result<Self, WorkspaceError> {
        let policy_version = policy_version.into();
        if !valid_text(&policy_version)
            || token.len() < MINIMUM_SECRET_BYTES
            || token.contains('\0')
            || cursor_key == [0; 32]
        {
            return Err(WorkspaceError::InvalidConfiguration);
        }
        let token_hash = secret_hash("engram.procedure-assessment.draft-token.v1", token);
        let configuration_hash = hash_value(
            "engram.procedure-assessment.draft-access-configuration.v1",
            &LocalCapabilityHashMaterial {
                schema_version: ACCESS_RECEIPT_SCHEMA_VERSION,
                mechanism: DraftAccessMechanism::DraftLocalCapabilityV1,
                scope: &scope,
                policy_version: &policy_version,
                token_hash: hex(&token_hash),
                expires_at,
                authority_evaluated: false,
            },
        )?;
        Ok(Self {
            gate: DraftAssessmentGate::LocalCapability(LocalCapability {
                scope,
                policy_version,
                token_hash,
                expires_at,
                configuration_hash,
            }),
            cursor_key,
        })
    }

    pub(crate) fn authorize(
        &self,
        attempt: &AssessmentAccessAttempt<'_>,
    ) -> Result<AssessmentPermit, WorkspaceError> {
        match &self.gate {
            DraftAssessmentGate::DenyAll => Err(WorkspaceError::AccessDenied),
            DraftAssessmentGate::LocalCapability(capability) => {
                if attempt.scope != capability.scope
                    || !valid_uuid_v7(attempt.execution_id)
                    || attempt.evaluated_at >= capability.expires_at
                    || !constant_time_eq(
                        &secret_hash("engram.procedure-assessment.draft-token.v1", attempt.token),
                        &capability.token_hash,
                    )
                {
                    return Err(WorkspaceError::AccessDenied);
                }
                Ok(AssessmentPermit {
                    scope: attempt.scope.clone(),
                    operation: attempt.operation,
                    execution_id: attempt.execution_id,
                    policy_version: capability.policy_version.clone(),
                    evaluated_at: attempt.evaluated_at,
                    expires_at: capability.expires_at,
                    configuration_hash: capability.configuration_hash.clone(),
                })
            }
        }
    }

    /// Binds a prospective append to the current projection and every reference
    /// eligible from revision zero. Evaluation time is intentionally excluded so
    /// GET and POST can independently compute the same gate.
    #[expect(
        clippy::unused_self,
        reason = "keeps the operation on the authorized workspace interface"
    )]
    pub(crate) fn append_gate(
        &self,
        permit: &AssessmentPermit,
        current: &ProjectionCursor,
        revision_zero: &ProcedureOperatorProjection,
    ) -> Result<AssessmentAppendGate, WorkspaceError> {
        if !matches!(
            permit.operation,
            AssessmentAccessOperation::Append | AssessmentAccessOperation::ReadLatest
        ) {
            return Err(WorkspaceError::AccessDenied);
        }
        let assessment_gate_hash = append_gate_hash(
            &permit.scope,
            permit.execution_id,
            &permit.policy_version,
            &permit.configuration_hash,
            current,
            revision_zero,
        )?;
        Ok(AssessmentAppendGate {
            assessment_gate_hash,
            actor_id: permit.scope.actor_id,
            mechanism: DraftAccessMechanism::DraftLocalCapabilityV1,
            policy_version: permit.policy_version.clone(),
            configuration_hash: permit.configuration_hash.clone(),
            expires_at: permit.expires_at,
            authority_evaluated: false,
        })
    }

    /// This is called only after the adapter has excluded exact replay. Replays
    /// return their originally stored access record and deliberately skip this
    /// current-head comparison.
    #[expect(
        clippy::unused_self,
        reason = "keeps the operation on the authorized workspace interface"
    )]
    pub(crate) fn accept_new_append(
        &self,
        permit: AssessmentPermit,
        gate: AssessmentAppendGate,
        submitted_gate_hash: &str,
    ) -> Result<AssessmentAccessRecord, WorkspaceError> {
        accept_new_append_record(permit, gate, submitted_gate_hash)
    }

    #[expect(
        clippy::unused_self,
        reason = "keeps the operation on the authorized workspace interface"
    )]
    pub(crate) fn validate_access_record_binding(
        &self,
        permit: &AssessmentPermit,
        revision_zero: &ProcedureOperatorProjection,
        assessment: &ProcedureAssessmentRecord,
        record: Option<&AssessmentAccessRecord>,
    ) -> Result<AssessmentAccessRecordStatus, WorkspaceError> {
        validate_access_record_binding(permit, revision_zero, assessment, record)
    }

    pub(crate) fn history_page(
        &self,
        permit: &AssessmentPermit,
        revision_zero: &ProcedureOperatorProjection,
        records: &[ProcedureAssessmentRecord],
        cursor: Option<&AssessmentHistoryCursor>,
        now: DateTime<Utc>,
    ) -> Result<AssessmentHistoryPage, WorkspaceError> {
        if permit.operation != AssessmentAccessOperation::ReadHistory
            || now < permit.evaluated_at
            || now >= permit.expires_at
        {
            return Err(WorkspaceError::AccessDenied);
        }
        let expected_scope_hash = history_scope_hash(&permit.scope, permit.execution_id)?;
        let (prefix, snapshot, before_revision, expires_at) = if let Some(cursor) = cursor {
            let payload = self.decode_history_cursor(cursor)?;
            if payload.scope_hash != expected_scope_hash
                || now >= payload.expires_at
                || !valid_projection_cursor(&payload.snapshot)
                || payload.before_revision == 0
                || payload.before_revision > payload.snapshot.revision.saturating_add(1)
            {
                return Err(WorkspaceError::CursorRejected);
            }
            let prefix_len = usize::try_from(payload.snapshot.revision)
                .map_err(|_| WorkspaceError::InvalidHistory)?;
            let prefix = records
                .get(..prefix_len)
                .ok_or(WorkspaceError::InvalidHistory)?;
            let folded = fold_assessments(permit.execution_id, revision_zero, prefix)
                .map_err(|_| WorkspaceError::InvalidHistory)?;
            if projection_cursor(&folded).map_err(|_| WorkspaceError::InvalidHistory)?
                != payload.snapshot
            {
                return Err(WorkspaceError::InvalidHistory);
            }
            (
                prefix,
                payload.snapshot,
                payload.before_revision,
                payload.expires_at,
            )
        } else {
            let folded = fold_assessments(permit.execution_id, revision_zero, records)
                .map_err(|_| WorkspaceError::InvalidHistory)?;
            let snapshot =
                projection_cursor(&folded).map_err(|_| WorkspaceError::InvalidHistory)?;
            let before_revision = snapshot
                .revision
                .checked_add(1)
                .ok_or(WorkspaceError::InvalidHistory)?;
            let cursor_expiry = now + Duration::seconds(HISTORY_CURSOR_TTL_SECONDS);
            let expires_at = std::cmp::min(cursor_expiry, permit.expires_at);
            (records, snapshot, before_revision, expires_at)
        };

        let page_records: Vec<_> = prefix
            .iter()
            .rev()
            .filter(|record| record.revision < before_revision)
            .take(HISTORY_PAGE_SIZE)
            .cloned()
            .collect();
        let next_cursor = page_records
            .last()
            .filter(|oldest| oldest.revision > 1)
            .map(|oldest| HistoryCursorPayload {
                schema_version: HISTORY_CURSOR_SCHEMA_VERSION,
                scope_hash: expected_scope_hash,
                snapshot: snapshot.clone(),
                before_revision: oldest.revision,
                expires_at,
            })
            .map(|payload| self.encode_history_cursor(&payload))
            .transpose()?;
        Ok(AssessmentHistoryPage {
            records: page_records,
            snapshot,
            next_cursor,
        })
    }

    #[cfg(test)]
    #[expect(
        clippy::unused_self,
        reason = "keeps the operation on the authorized workspace interface"
    )]
    pub(crate) fn evidence_provenance(
        &self,
        permit: &AssessmentPermit,
        revision_zero: &ProcedureOperatorProjection,
        records: &[ProcedureAssessmentRecord],
        evidence_ref: &str,
    ) -> Result<EvidenceReferenceProvenance, WorkspaceError> {
        if permit.operation != AssessmentAccessOperation::ReadEvidenceProvenance {
            return Err(WorkspaceError::AccessDenied);
        }
        if !valid_text(evidence_ref) {
            return Err(WorkspaceError::EvidenceReferenceNotFound);
        }
        fold_assessments(permit.execution_id, revision_zero, records)
            .map_err(|_| WorkspaceError::InvalidHistory)?;

        build_evidence_provenance(revision_zero, records, evidence_ref)
    }

    #[expect(
        clippy::unused_self,
        reason = "keeps the operation on the authorized workspace interface"
    )]
    pub(crate) fn evidence_provenance_all(
        &self,
        permit: &AssessmentPermit,
        revision_zero: &ProcedureOperatorProjection,
        records: &[ProcedureAssessmentRecord],
    ) -> Result<Vec<EvidenceReferenceProvenance>, WorkspaceError> {
        if permit.operation != AssessmentAccessOperation::ReadEvidenceProvenance {
            return Err(WorkspaceError::AccessDenied);
        }
        fold_assessments(permit.execution_id, revision_zero, records)
            .map_err(|_| WorkspaceError::InvalidHistory)?;
        revision_zero_evidence_order(revision_zero)
            .into_iter()
            .map(|reference| build_evidence_provenance(revision_zero, records, reference))
            .collect()
    }

    fn encode_history_cursor(
        &self,
        payload: &HistoryCursorPayload,
    ) -> Result<AssessmentHistoryCursor, WorkspaceError> {
        let bytes = serde_json::to_vec(payload).map_err(|_| WorkspaceError::InvalidHistory)?;
        let tag = keyed_hash(
            &self.cursor_key,
            "engram.procedure-assessment.history-cursor.v1",
            &bytes,
        );
        Ok(AssessmentHistoryCursor(format!(
            "v1.{}.{}",
            hex(&bytes),
            hex(&tag)
        )))
    }

    fn decode_history_cursor(
        &self,
        cursor: &AssessmentHistoryCursor,
    ) -> Result<HistoryCursorPayload, WorkspaceError> {
        if cursor.0.len() > HISTORY_CURSOR_MAX_BYTES {
            return Err(WorkspaceError::CursorRejected);
        }
        let mut parts = cursor.0.split('.');
        let (Some(version), Some(payload), Some(tag), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(WorkspaceError::CursorRejected);
        };
        if version != "v1" || !valid_lower_hex(payload) || !valid_hash(tag) {
            return Err(WorkspaceError::CursorRejected);
        }
        let bytes = unhex(payload).ok_or(WorkspaceError::CursorRejected)?;
        let supplied_tag = unhex(tag).ok_or(WorkspaceError::CursorRejected)?;
        let expected_tag = keyed_hash(
            &self.cursor_key,
            "engram.procedure-assessment.history-cursor.v1",
            &bytes,
        );
        if !constant_time_eq(&supplied_tag, &expected_tag) {
            return Err(WorkspaceError::CursorRejected);
        }
        let decoded: HistoryCursorPayload =
            serde_json::from_slice(&bytes).map_err(|_| WorkspaceError::CursorRejected)?;
        if decoded.schema_version != HISTORY_CURSOR_SCHEMA_VERSION
            || !valid_hash(&decoded.scope_hash)
        {
            return Err(WorkspaceError::CursorRejected);
        }
        Ok(decoded)
    }
}

fn accept_new_append_record(
    permit: AssessmentPermit,
    gate: AssessmentAppendGate,
    submitted_gate_hash: &str,
) -> Result<AssessmentAccessRecord, WorkspaceError> {
    if permit.operation != AssessmentAccessOperation::Append
        || !valid_hash(&gate.assessment_gate_hash)
        || gate.actor_id != permit.scope.actor_id
        || gate.mechanism != DraftAccessMechanism::DraftLocalCapabilityV1
        || gate.policy_version != permit.policy_version
        || gate.configuration_hash != permit.configuration_hash
        || gate.expires_at != permit.expires_at
        || gate.authority_evaluated
        || !valid_hash(submitted_gate_hash)
        || !constant_time_eq(
            gate.assessment_gate_hash.as_bytes(),
            submitted_gate_hash.as_bytes(),
        )
    {
        return Err(WorkspaceError::GateMismatch);
    }
    AssessmentAccessRecord::new(AssessmentAccessReceipt {
        schema_version: ACCESS_RECEIPT_SCHEMA_VERSION,
        decision: AssessmentAccessDecision::Allowed,
        mechanism: DraftAccessMechanism::DraftLocalCapabilityV1,
        tenant_id: permit.scope.tenant_id,
        site_id: permit.scope.site_id,
        actor_id: permit.scope.actor_id,
        purpose: permit.scope.purpose,
        operation: AssessmentAccessOperation::Append,
        execution_id: permit.execution_id,
        policy_version: permit.policy_version,
        evaluated_at: permit.evaluated_at,
        expires_at: permit.expires_at,
        configuration_hash: permit.configuration_hash,
        authority_evaluated: false,
        assessment_gate_hash: gate.assessment_gate_hash,
    })
}

fn build_evidence_provenance(
    revision_zero: &ProcedureOperatorProjection,
    records: &[ProcedureAssessmentRecord],
    evidence_ref: &str,
) -> Result<EvidenceReferenceProvenance, WorkspaceError> {
    let mut origins = Vec::new();
    for effect in &revision_zero.effects {
        if effect
            .evidence_refs
            .iter()
            .any(|reference| reference == evidence_ref)
        {
            origins.push(EvidenceReferenceOrigin::Effect {
                sequence: effect.sequence,
            });
        }
    }
    if matches!(
        &revision_zero.termination,
        ProcedureOperatorTermination::SafeStopped { evidence_ref: reference, .. }
            if reference == evidence_ref
    ) {
        origins.push(EvidenceReferenceOrigin::SafeStop);
    }
    if origins.is_empty() {
        return Err(WorkspaceError::EvidenceReferenceNotFound);
    }

    let reused: Vec<_> = records
        .iter()
        .filter(|record| {
            record.effect_refinements.iter().any(|refinement| {
                refinement
                    .evidence_refs
                    .iter()
                    .any(|reference| reference == evidence_ref)
            })
        })
        .collect();
    Ok(EvidenceReferenceProvenance {
        evidence_ref: evidence_ref.to_owned(),
        status: EvidenceReferenceStatus::ReceiptOnly,
        origins,
        assessment_reuse_count: u64::try_from(reused.len())
            .map_err(|_| WorkspaceError::InvalidHistory)?,
        latest_reuse_revision: reused.last().map(|record| record.revision),
    })
}

#[derive(Serialize)]
struct LocalCapabilityHashMaterial<'a> {
    schema_version: u8,
    mechanism: DraftAccessMechanism,
    scope: &'a AssessmentScope,
    policy_version: &'a str,
    token_hash: String,
    expires_at: DateTime<Utc>,
    authority_evaluated: bool,
}

#[derive(Serialize)]
struct AppendGateHashMaterial<'a> {
    schema_version: u8,
    mechanism: DraftAccessMechanism,
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: &'a str,
    operation: AssessmentAccessOperation,
    execution_id: Uuid,
    policy_version: &'a str,
    configuration_hash: &'a str,
    authority_evaluated: bool,
    current: &'a ProjectionCursor,
    revision_zero_evidence_refs: Vec<&'a str>,
}

#[derive(Serialize)]
struct HistoryScopeHashMaterial<'a> {
    scope: &'a AssessmentScope,
    execution_id: Uuid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct HistoryCursorPayload {
    schema_version: u8,
    scope_hash: String,
    snapshot: ProjectionCursor,
    before_revision: u64,
    expires_at: DateTime<Utc>,
}

fn history_scope_hash(
    scope: &AssessmentScope,
    execution_id: Uuid,
) -> Result<String, WorkspaceError> {
    hash_value(
        "engram.procedure-assessment.history-scope.v1",
        &HistoryScopeHashMaterial {
            scope,
            execution_id,
        },
    )
}

fn append_gate_hash(
    scope: &AssessmentScope,
    execution_id: Uuid,
    policy_version: &str,
    configuration_hash: &str,
    current: &ProjectionCursor,
    revision_zero: &ProcedureOperatorProjection,
) -> Result<String, WorkspaceError> {
    if !valid_uuid_v7(execution_id)
        || !valid_text(policy_version)
        || !valid_hash(configuration_hash)
        || !valid_projection_cursor(current)
    {
        return Err(WorkspaceError::InvalidHistory);
    }
    fold_assessments(execution_id, revision_zero, &[])
        .map_err(|_| WorkspaceError::InvalidHistory)?;
    if current.revision == 0
        && projection_cursor(revision_zero).map_err(|_| WorkspaceError::InvalidHistory)? != *current
    {
        return Err(WorkspaceError::InvalidHistory);
    }
    hash_value(
        "engram.procedure-assessment.append-gate.v1",
        &AppendGateHashMaterial {
            schema_version: ACCESS_RECEIPT_SCHEMA_VERSION,
            mechanism: DraftAccessMechanism::DraftLocalCapabilityV1,
            tenant_id: scope.tenant_id,
            site_id: scope.site_id,
            actor_id: scope.actor_id,
            purpose: &scope.purpose,
            operation: AssessmentAccessOperation::Append,
            execution_id,
            policy_version,
            configuration_hash,
            authority_evaluated: false,
            current,
            revision_zero_evidence_refs: revision_zero_evidence_order(revision_zero),
        },
    )
}

fn receipt_hash(receipt: &AssessmentAccessReceipt) -> Result<String, WorkspaceError> {
    hash_value(
        "engram.procedure-assessment.draft-access-receipt.v1",
        receipt,
    )
}

fn validate_receipt(receipt: &AssessmentAccessReceipt) -> Result<(), WorkspaceError> {
    if receipt.schema_version != ACCESS_RECEIPT_SCHEMA_VERSION
        || receipt.decision != AssessmentAccessDecision::Allowed
        || receipt.mechanism != DraftAccessMechanism::DraftLocalCapabilityV1
        || receipt.operation != AssessmentAccessOperation::Append
        || !valid_uuid_v7(receipt.execution_id)
        || !valid_text(&receipt.policy_version)
        || receipt.evaluated_at >= receipt.expires_at
        || !valid_hash(&receipt.configuration_hash)
        || receipt.authority_evaluated
        || !valid_hash(&receipt.assessment_gate_hash)
    {
        return Err(WorkspaceError::InvalidAccessRecord);
    }
    AssessmentScope::new(
        receipt.tenant_id,
        receipt.site_id,
        receipt.actor_id,
        receipt.purpose.clone(),
    )
    .map_err(|_| WorkspaceError::InvalidAccessRecord)?;
    Ok(())
}

fn hash_value<T: Serialize>(domain: &str, value: &T) -> Result<String, WorkspaceError> {
    let bytes = serde_json::to_vec(value).map_err(|_| WorkspaceError::InvalidConfiguration)?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(&(bytes.len() as u64).to_be_bytes());
    hasher.update(&bytes);
    Ok(hasher.finalize().to_hex().to_string())
}

fn secret_hash(domain: &str, secret: &str) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(&(secret.len() as u64).to_be_bytes());
    hasher.update(secret.as_bytes());
    *hasher.finalize().as_bytes()
}

fn keyed_hash(key: &[u8; 32], domain: &str, bytes: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new_keyed(key);
    hasher.update(domain.as_bytes());
    hasher.update(&[0]);
    hasher.update(&(bytes.len() as u64).to_be_bytes());
    hasher.update(bytes);
    *hasher.finalize().as_bytes()
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0_u8, |difference, (left, right)| {
            difference | (left ^ right)
        })
        == 0
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

fn unhex(value: &str) -> Option<Vec<u8>> {
    if !value.len().is_multiple_of(2) {
        return None;
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16)?;
            let low = (pair[1] as char).to_digit(16)?;
            u8::try_from((high << 4) | low).ok()
        })
        .collect()
}

fn valid_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains('\0')
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn valid_lower_hex(value: &str) -> bool {
    !value.is_empty()
        && value.len().is_multiple_of(2)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn valid_projection_cursor(cursor: &ProjectionCursor) -> bool {
    cursor.revision <= MAX_PROJECTION_REVISION && valid_hash(&cursor.projection_hash)
}

fn valid_uuid_v7(value: Uuid) -> bool {
    value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use engram_execution::ProcedureEffectVerdict;
    use uuid::Uuid;

    use super::super::{
        append_assessment, projection_cursor, AppendAssessmentCommand, AssessmentAppend,
        AssessmentProvenance, EffectRefinement, ProcedureCompensationProjection,
        ProcedureLateEvidenceProjection, ProcedureOperatorEffect, ProcedureOperatorProjection,
        ProcedureOperatorTermination,
    };
    use super::{
        AssessmentAccessAttempt, AssessmentAccessDecision, AssessmentAccessOperation,
        AssessmentAccessRecordStatus, AssessmentScope, AssessmentWorkspace, DraftAccessMechanism,
        EvidenceReferenceOrigin, EvidenceReferenceStatus, WorkspaceError,
    };

    fn id(suffix: u64) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[..6].copy_from_slice(&[0x01, 0x94, 0, 0, 0, 0]);
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[8..].copy_from_slice(&(0x8000_0000_0000_0000_u64 | suffix).to_be_bytes());
        Uuid::from_bytes(bytes)
    }

    fn at(second: i64) -> chrono::DateTime<Utc> {
        Utc.timestamp_opt(second, 0).single().expect("valid time")
    }

    fn scope() -> AssessmentScope {
        AssessmentScope::new(id(1), id(2), id(3), "quality-review").expect("valid scope")
    }

    fn revision_zero() -> ProcedureOperatorProjection {
        ProcedureOperatorProjection {
            schema_version: 1,
            revision: 0,
            termination: ProcedureOperatorTermination::SafeStopped {
                cancellation_id: id(30).to_string(),
                evidence_ref: "fixture://safe-stop".to_owned(),
            },
            effect_verdict_at_termination: ProcedureEffectVerdict::Unknown,
            effects: vec![
                ProcedureOperatorEffect {
                    sequence: 1,
                    effect: "held($item)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "EFFECT_EVIDENCE_UNRESOLVED".to_owned(),
                    evidence_refs: vec!["fixture://grasp".to_owned()],
                },
                ProcedureOperatorEffect {
                    sequence: 2,
                    effect: "located_in($item,$destination)".to_owned(),
                    expected: true,
                    verdict: "UNKNOWN".to_owned(),
                    reason_code: "SAFE_STOPPED_BEFORE_EFFECT_VERIFIED".to_owned(),
                    evidence_refs: Vec::new(),
                },
            ],
            compensation: ProcedureCompensationProjection {
                needed: "UNKNOWN".to_owned(),
                reason_codes: vec![
                    "EFFECTS_UNRESOLVED".to_owned(),
                    "NO_COMPENSATION_POLICY_DECISION".to_owned(),
                ],
                action_authorized: false,
            },
            late_evidence: ProcedureLateEvidenceProjection {
                apply_as: "APPEND_AND_REPROJECT".to_owned(),
                fresh_authorization_required: true,
                may_change: vec![
                    "EFFECT_VERDICTS".to_owned(),
                    "COMPENSATION_NEEDED".to_owned(),
                    "CURRENT_ASSURANCE".to_owned(),
                ],
                cannot_change: vec![
                    "ACTION_OUTCOME_STATUS".to_owned(),
                    "EXECUTION_HISTORY".to_owned(),
                    "RECORDED_TERMINATION".to_owned(),
                ],
            },
        }
    }

    fn workspace() -> AssessmentWorkspace {
        AssessmentWorkspace::local_capability(
            scope(),
            "draft-v1",
            "correct horse battery staple 1234",
            at(2_000),
            [7; 32],
        )
        .expect("valid capability")
    }

    fn permit(operation: AssessmentAccessOperation, evaluated_at: i64) -> super::AssessmentPermit {
        workspace()
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                operation,
                id(4),
                "correct horse battery staple 1234",
                at(evaluated_at),
            ))
            .expect("valid capability")
    }

    fn provenance() -> AssessmentProvenance {
        AssessmentProvenance {
            actor_id: id(3),
            projector_id: "engram-http/procedure-assessment".to_owned(),
            projector_version: "draft-1".to_owned(),
            recorded_at: at(100),
        }
    }

    fn history(
        count: u64,
    ) -> (
        ProcedureOperatorProjection,
        Vec<super::ProcedureAssessmentRecord>,
    ) {
        let root = revision_zero();
        let mut records = Vec::new();
        for offset in 0..count {
            let current = records
                .last()
                .map_or(&root, |record: &super::ProcedureAssessmentRecord| {
                    &record.resulting_projection
                });
            let command = AppendAssessmentCommand {
                assessment_id: id(100 + offset),
                execution_id: id(4),
                based_on: projection_cursor(current).expect("projection hashes"),
                effect_refinements: vec![EffectRefinement {
                    sequence: 1,
                    verdict: ProcedureEffectVerdict::Achieved,
                    reason_code: "LATE_EVIDENCE_SUPPORTS_EFFECT".to_owned(),
                    evidence_refs: vec!["fixture://grasp".to_owned()],
                }],
            };
            let AssessmentAppend::Appended(record) =
                append_assessment(id(4), &root, &records, &command, &provenance())
                    .expect("valid append")
            else {
                unreachable!()
            };
            records.push(record);
        }
        (root, records)
    }

    #[test]
    fn assessment_access_denies_by_default() {
        let workspace = AssessmentWorkspace::deny_all([7; 32]);
        let attempt = AssessmentAccessAttempt::new(
            scope(),
            AssessmentAccessOperation::Append,
            id(4),
            "presented-token",
            at(100),
        );

        assert_eq!(
            workspace.authorize(&attempt),
            Err(WorkspaceError::AccessDenied)
        );
    }

    #[test]
    fn local_capability_requires_exact_actor_purpose_token_and_unexpired_time() {
        assert!(matches!(
            AssessmentWorkspace::local_capability(
                scope(),
                "draft-v1",
                "too-short",
                at(2_000),
                [7; 32],
            ),
            Err(WorkspaceError::InvalidConfiguration)
        ));
        assert!(matches!(
            AssessmentWorkspace::local_capability(
                scope(),
                "draft-v1",
                "correct horse battery staple 1234",
                at(2_000),
                [0; 32],
            ),
            Err(WorkspaceError::InvalidConfiguration)
        ));
        let workspace = workspace();
        let allowed = AssessmentAccessAttempt::new(
            scope(),
            AssessmentAccessOperation::Append,
            id(4),
            "correct horse battery staple 1234",
            at(100),
        );

        let permit = workspace
            .authorize(&allowed)
            .expect("exact capability allows");
        assert_eq!(permit.scope, scope());
        assert_eq!(permit.policy_version, "draft-v1");
        assert_eq!(permit.evaluated_at, at(100));
        assert_eq!(permit.expires_at, at(2_000));
        assert_eq!(permit.configuration_hash.len(), 64);

        let mut wrong_actor = scope();
        wrong_actor.actor_id = id(9);
        for denied in [
            AssessmentAccessAttempt::new(
                wrong_actor,
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(100),
            ),
            AssessmentAccessAttempt::new(
                AssessmentScope::new(id(1), id(2), id(3), "other-purpose").unwrap(),
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(100),
            ),
            AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(4),
                "wrong token",
                at(100),
            ),
            AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(2_000),
            ),
        ] {
            assert_eq!(
                workspace.authorize(&denied),
                Err(WorkspaceError::AccessDenied)
            );
        }
    }

    #[test]
    fn append_gate_is_time_independent_projection_and_evidence_bound() {
        let workspace = workspace();
        let root = revision_zero();
        let cursor = projection_cursor(&root).unwrap();
        let append_100 = workspace
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(100),
            ))
            .unwrap();
        let append_101 = workspace
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(101),
            ))
            .unwrap();
        let latest = workspace
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::ReadLatest,
                id(4),
                "correct horse battery staple 1234",
                at(102),
            ))
            .unwrap();

        let gate = workspace.append_gate(&append_100, &cursor, &root).unwrap();
        assert_eq!(
            gate,
            workspace.append_gate(&append_101, &cursor, &root).unwrap()
        );
        assert_eq!(
            gate,
            workspace.append_gate(&latest, &cursor, &root).unwrap()
        );

        let mut changed_root = root.clone();
        changed_root.effects[0]
            .evidence_refs
            .push("fixture://alternate-grasp".to_owned());
        let changed_cursor = projection_cursor(&changed_root).unwrap();
        assert_ne!(
            gate,
            workspace
                .append_gate(&append_100, &changed_cursor, &changed_root)
                .unwrap()
        );
        let advanced = super::ProjectionCursor {
            revision: 1,
            projection_hash: "0".repeat(64),
        };
        assert_ne!(
            gate,
            workspace
                .append_gate(&append_100, &advanced, &root)
                .unwrap()
        );

        let version_two = AssessmentWorkspace::local_capability(
            scope(),
            "draft-v2",
            "correct horse battery staple 1234",
            at(2_000),
            [7; 32],
        )
        .unwrap();
        let version_two_permit = version_two
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(4),
                "correct horse battery staple 1234",
                at(100),
            ))
            .unwrap();
        assert_ne!(
            gate,
            version_two
                .append_gate(&version_two_permit, &cursor, &root)
                .unwrap()
        );
        let other_execution = workspace
            .authorize(&AssessmentAccessAttempt::new(
                scope(),
                AssessmentAccessOperation::Append,
                id(5),
                "correct horse battery staple 1234",
                at(100),
            ))
            .unwrap();
        assert_ne!(
            gate,
            workspace
                .append_gate(&other_execution, &cursor, &root)
                .unwrap()
        );
    }

    #[test]
    fn new_append_emits_exact_flat_draft_receipt() {
        let workspace = workspace();
        let root = revision_zero();
        let append_permit = permit(AssessmentAccessOperation::Append, 100);
        let gate = workspace
            .append_gate(&append_permit, &projection_cursor(&root).unwrap(), &root)
            .unwrap();
        assert_eq!(gate.actor_id, scope().actor_id);
        assert_eq!(gate.mechanism, DraftAccessMechanism::DraftLocalCapabilityV1);
        assert_eq!(gate.policy_version, "draft-v1");
        assert_eq!(gate.configuration_hash, append_permit.configuration_hash);
        assert_eq!(gate.expires_at, at(2_000));
        assert!(!gate.authority_evaluated);
        assert_eq!(
            workspace.accept_new_append(append_permit.clone(), gate.clone(), &"0".repeat(64),),
            Err(WorkspaceError::GateMismatch)
        );
        let mut forged_metadata = gate.clone();
        forged_metadata.authority_evaluated = true;
        assert_eq!(
            workspace.accept_new_append(
                append_permit.clone(),
                forged_metadata,
                &gate.assessment_gate_hash,
            ),
            Err(WorkspaceError::GateMismatch)
        );
        let record = workspace
            .accept_new_append(append_permit, gate.clone(), &gate.assessment_gate_hash)
            .expect("matching gate accepted");

        assert_eq!(record.receipt.schema_version, 1);
        assert_eq!(record.receipt.decision, AssessmentAccessDecision::Allowed);
        assert_eq!(
            record.receipt.mechanism,
            DraftAccessMechanism::DraftLocalCapabilityV1
        );
        assert!(!record.receipt.authority_evaluated);
        assert_eq!(record.receipt.policy_version, "draft-v1");
        assert_eq!(record.receipt_hash.len(), 64);

        let json = serde_json::to_value(&record.receipt).unwrap();
        let mut keys: Vec<_> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "actor_id",
                "assessment_gate_hash",
                "authority_evaluated",
                "configuration_hash",
                "decision",
                "evaluated_at",
                "execution_id",
                "expires_at",
                "mechanism",
                "operation",
                "policy_version",
                "purpose",
                "schema_version",
                "site_id",
                "tenant_id",
            ]
        );
        assert_eq!(json["mechanism"], "DRAFT_LOCAL_CAPABILITY_V1");
        assert_eq!(json["authority_evaluated"], false);
        assert!(!serde_json::to_string(&record)
            .unwrap()
            .contains("correct horse"));
    }

    #[test]
    fn access_receipt_binding_and_legacy_state_are_validated() {
        let workspace = workspace();
        let root = revision_zero();
        let append_permit = permit(AssessmentAccessOperation::Append, 100);
        let gate = workspace
            .append_gate(&append_permit, &projection_cursor(&root).unwrap(), &root)
            .unwrap();
        let record = workspace
            .accept_new_append(append_permit, gate.clone(), &gate.assessment_gate_hash)
            .unwrap();

        let (history_root, assessments) = history(2);
        let read_permit = permit(AssessmentAccessOperation::ReadHistory, 101);
        assert_eq!(
            workspace.validate_access_record_binding(
                &read_permit,
                &history_root,
                &assessments[0],
                Some(&record),
            ),
            Ok(AssessmentAccessRecordStatus::Validated)
        );
        assert_eq!(
            workspace.validate_access_record_binding(
                &read_permit,
                &history_root,
                &assessments[1],
                Some(&record),
            ),
            Err(WorkspaceError::InvalidAccessRecord),
            "a valid receipt must not be reusable on a different revision",
        );
        assert_eq!(
            workspace.validate_access_record_binding(
                &read_permit,
                &history_root,
                &assessments[0],
                None,
            ),
            Ok(AssessmentAccessRecordStatus::Legacy)
        );
        let other_reader_scope =
            AssessmentScope::new(id(1), id(2), id(9), "quality-review").unwrap();
        let other_reader_workspace = AssessmentWorkspace::local_capability(
            other_reader_scope.clone(),
            "draft-v1",
            "other reader capability token 1234",
            at(2_000),
            [7; 32],
        )
        .unwrap();
        let other_reader = other_reader_workspace
            .authorize(&AssessmentAccessAttempt::new(
                other_reader_scope,
                AssessmentAccessOperation::ReadHistory,
                id(4),
                "other reader capability token 1234",
                at(101),
            ))
            .unwrap();
        assert_eq!(
            other_reader_workspace.validate_access_record_binding(
                &other_reader,
                &history_root,
                &assessments[0],
                Some(&record),
            ),
            Ok(AssessmentAccessRecordStatus::Validated)
        );
    }

    #[test]
    fn access_receipt_rejects_scope_receipt_and_hash_tampering() {
        let workspace = workspace();
        let root = revision_zero();
        let append_permit = permit(AssessmentAccessOperation::Append, 100);
        let gate = workspace
            .append_gate(&append_permit, &projection_cursor(&root).unwrap(), &root)
            .unwrap();
        let record = workspace
            .accept_new_append(append_permit, gate.clone(), &gate.assessment_gate_hash)
            .unwrap();
        let (history_root, assessments) = history(2);
        let read_permit = permit(AssessmentAccessOperation::ReadHistory, 101);

        let mut wrong_scope = read_permit.clone();
        wrong_scope.scope.purpose = "other-purpose".to_owned();
        assert_eq!(
            workspace.validate_access_record_binding(
                &wrong_scope,
                &history_root,
                &assessments[0],
                Some(&record),
            ),
            Err(WorkspaceError::InvalidAccessRecord)
        );

        let mut changed_receipt = record.clone();
        changed_receipt.receipt.purpose = "other-purpose".to_owned();
        assert_eq!(
            workspace.validate_access_record_binding(
                &read_permit,
                &history_root,
                &assessments[0],
                Some(&changed_receipt),
            ),
            Err(WorkspaceError::InvalidAccessRecord)
        );
        let mut changed_hash = record;
        let replacement = if changed_hash.receipt_hash.starts_with('0') {
            "1"
        } else {
            "0"
        };
        changed_hash.receipt_hash.replace_range(..1, replacement);
        assert_eq!(
            workspace.validate_access_record_binding(
                &read_permit,
                &history_root,
                &assessments[0],
                Some(&changed_hash),
            ),
            Err(WorkspaceError::InvalidAccessRecord)
        );
    }

    #[test]
    fn history_cursor_is_tamper_expiry_and_scope_bound() {
        let workspace = workspace();
        let (root, records) = history(30);
        let history_permit = permit(AssessmentAccessOperation::ReadHistory, 100);
        let first = workspace
            .history_page(&history_permit, &root, &records, None, at(100))
            .unwrap();
        assert_eq!(
            first
                .records
                .iter()
                .map(|record| record.revision)
                .collect::<Vec<_>>(),
            (6..=30).rev().collect::<Vec<_>>()
        );
        assert_eq!(first.snapshot.revision, 30);
        let cursor = first.next_cursor.expect("more history");
        assert!(!cursor.0.contains(&scope().actor_id.to_string()));

        let mut tampered = cursor.clone();
        let last = tampered.0.pop().unwrap();
        tampered.0.push(if last == '0' { '1' } else { '0' });
        assert_eq!(
            workspace.history_page(&history_permit, &root, &records, Some(&tampered), at(101)),
            Err(WorkspaceError::CursorRejected)
        );
        let mut noncanonical = cursor.clone();
        let payload_end = noncanonical.0[3..].find('.').unwrap() + 3;
        let changed = noncanonical.0[3..payload_end]
            .bytes()
            .position(|byte| (b'a'..=b'f').contains(&byte))
            .unwrap()
            + 3;
        let uppercase = noncanonical.0[changed..=changed].to_uppercase();
        noncanonical.0.replace_range(changed..=changed, &uppercase);
        assert_eq!(
            workspace.history_page(
                &history_permit,
                &root,
                &records,
                Some(&noncanonical),
                at(101),
            ),
            Err(WorkspaceError::CursorRejected)
        );
        let oversized = super::AssessmentHistoryCursor("a".repeat(2_049));
        assert_eq!(
            workspace.history_page(&history_permit, &root, &records, Some(&oversized), at(101),),
            Err(WorkspaceError::CursorRejected)
        );
        assert_eq!(
            workspace.history_page(&history_permit, &root, &records, Some(&cursor), at(1_000)),
            Err(WorkspaceError::CursorRejected)
        );

        let other_scope = AssessmentScope::new(id(1), id(2), id(9), "quality-review").unwrap();
        let other_workspace = AssessmentWorkspace::local_capability(
            other_scope.clone(),
            "draft-v1",
            "other history capability token 1234",
            at(2_000),
            [7; 32],
        )
        .unwrap();
        let other_permit = other_workspace
            .authorize(&AssessmentAccessAttempt::new(
                other_scope,
                AssessmentAccessOperation::ReadHistory,
                id(4),
                "other history capability token 1234",
                at(100),
            ))
            .unwrap();
        assert_eq!(
            other_workspace.history_page(&other_permit, &root, &records, Some(&cursor), at(101)),
            Err(WorkspaceError::CursorRejected)
        );
    }

    #[test]
    fn history_snapshot_excludes_concurrent_appends_and_rejects_gaps() {
        let workspace = workspace();
        let (root, records_30) = history(30);
        let history_permit = permit(AssessmentAccessOperation::ReadHistory, 100);
        let first = workspace
            .history_page(&history_permit, &root, &records_30, None, at(100))
            .unwrap();
        let cursor = first.next_cursor.unwrap();
        let (_, records_31) = history(31);
        let second = workspace
            .history_page(&history_permit, &root, &records_31, Some(&cursor), at(101))
            .unwrap();
        assert_eq!(second.snapshot.revision, 30);
        assert_eq!(
            second
                .records
                .iter()
                .map(|record| record.revision)
                .collect::<Vec<_>>(),
            (1..=5).rev().collect::<Vec<_>>()
        );
        assert!(second.next_cursor.is_none());

        let mut gapped = records_30;
        gapped[4].revision = 99;
        assert_eq!(
            workspace.history_page(&history_permit, &root, &gapped, None, at(100)),
            Err(WorkspaceError::InvalidHistory)
        );
    }

    #[test]
    fn provenance_reports_revision_zero_origins_and_assessment_reuse_only() {
        let workspace = workspace();
        let (root, records) = history(2);
        let provenance_permit = permit(AssessmentAccessOperation::ReadEvidenceProvenance, 100);
        let result = workspace
            .evidence_provenance(&provenance_permit, &root, &records, "fixture://grasp")
            .unwrap();

        assert_eq!(result.status, EvidenceReferenceStatus::ReceiptOnly);
        assert_eq!(
            result.origins,
            [EvidenceReferenceOrigin::Effect { sequence: 1 }]
        );
        assert_eq!(result.assessment_reuse_count, 2);
        assert_eq!(result.latest_reuse_revision, Some(2));

        let safe_stop = workspace
            .evidence_provenance(&provenance_permit, &root, &records, "fixture://safe-stop")
            .unwrap();
        assert_eq!(safe_stop.origins, [EvidenceReferenceOrigin::SafeStop]);
        assert_eq!(safe_stop.assessment_reuse_count, 0);
        assert_eq!(safe_stop.latest_reuse_revision, None);
        let all = workspace
            .evidence_provenance_all(&provenance_permit, &root, &records)
            .unwrap();
        assert_eq!(
            all.iter()
                .map(|entry| entry.evidence_ref.as_str())
                .collect::<Vec<_>>(),
            ["fixture://grasp", "fixture://safe-stop"]
        );
        assert_eq!(
            workspace
                .evidence_provenance(&provenance_permit, &root, &records, "fixture://unknown",),
            Err(WorkspaceError::EvidenceReferenceNotFound)
        );
        assert_eq!(
            serde_json::to_value(EvidenceReferenceStatus::ReceiptOnly).unwrap(),
            "RECEIPT_ONLY"
        );
    }
}
