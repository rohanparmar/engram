//! Local typed identity evidence; deliberately separate from validator v1 reasons.
use super::ReviewQualification;
use engram_core::claim::ExactTimestamp;
use engram_core::proto::{
    homewalk_world_candidate::ProposedValue, scalar_value::Value, HomewalkCandidateReference,
    HomewalkSourceSelection,
};
use engram_validators::homewalk_demo::Reason;
use uuid::Uuid;

/// Outcome of only the supported SUBJECT/OBJECT identity obligation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityCheckState {
    Current,
    Unavailable,
    NoLongerCurrent,
    Rejected,
    Unresolved,
}

/// Source-bound current canonical identity, never a reusable permit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurrentNativeIdentity {
    pub(crate) observed: Uuid,
    pub(crate) resolved: Uuid,
    pub(crate) hypothesis: Uuid,
    pub(crate) resolution: Uuid,
    pub(crate) mapping: Uuid,
    pub(crate) merge: Option<Uuid>,
    pub(crate) declaration: Uuid,
    pub(crate) assessment: Uuid,
    pub(crate) model_actor: Uuid,
    pub(crate) review: Uuid,
    pub(crate) human_actor: Uuid,
    pub(crate) mapping_wire_sha256: [u8; 32],
    pub(crate) observation_segment: Uuid,
}
impl CurrentNativeIdentity {
    #[must_use]
    pub const fn observed_entity_id(&self) -> Uuid {
        self.observed
    }
    #[must_use]
    pub const fn resolved_entity_id(&self) -> Uuid {
        self.resolved
    }
    #[must_use]
    pub const fn hypothesis_id(&self) -> Uuid {
        self.hypothesis
    }
    #[must_use]
    pub const fn resolution_id(&self) -> Uuid {
        self.resolution
    }
    #[must_use]
    pub const fn mapping_event_id(&self) -> Uuid {
        self.mapping
    }
    #[must_use]
    pub const fn merge_id(&self) -> Option<Uuid> {
        self.merge
    }
    #[must_use]
    pub const fn declaration_event_id(&self) -> Uuid {
        self.declaration
    }
    #[must_use]
    pub const fn assessment_event_id(&self) -> Uuid {
        self.assessment
    }
    #[must_use]
    pub const fn model_actor_id(&self) -> Uuid {
        self.model_actor
    }
    #[must_use]
    pub const fn review_event_id(&self) -> Uuid {
        self.review
    }
    #[must_use]
    pub const fn human_actor_id(&self) -> Uuid {
        self.human_actor
    }
    #[must_use]
    pub const fn mapping_wire_sha256(&self) -> &[u8; 32] {
        &self.mapping_wire_sha256
    }
    #[must_use]
    pub const fn observation_segment_id(&self) -> Uuid {
        self.observation_segment
    }
}

/// Exact candidate/slot lineage with explicit absence of a current result.
#[derive(Clone, Debug, PartialEq)]
pub struct CandidateIdentityCheck {
    pub(crate) candidate: HomewalkCandidateReference,
    pub(crate) external_identity: String,
    pub(crate) sources: Vec<HomewalkSourceSelection>,
    pub(crate) state: IdentityCheckState,
    pub(crate) current: Option<CurrentNativeIdentity>,
    pub(crate) review_hypothesis: Option<Uuid>,
}
impl CandidateIdentityCheck {
    #[must_use]
    pub fn candidate_id(&self) -> &str {
        &self.candidate.external_candidate_id
    }
    #[must_use]
    pub const fn candidate(&self) -> &HomewalkCandidateReference {
        &self.candidate
    }
    #[must_use]
    pub fn external_identity_id(&self) -> &str {
        &self.external_identity
    }
    #[must_use]
    pub const fn slot(&self) -> engram_core::proto::HomewalkIdentitySlot {
        engram_core::proto::HomewalkIdentitySlot::Subject
    }
    #[must_use]
    pub const fn identity_kind(&self) -> engram_core::proto::HomewalkObservedIdentityKind {
        engram_core::proto::HomewalkObservedIdentityKind::Object
    }
    #[must_use]
    pub fn sources(&self) -> &[HomewalkSourceSelection] {
        &self.sources
    }
    #[must_use]
    pub const fn state(&self) -> IdentityCheckState {
        self.state
    }
    /// Retained owner-validated review navigation; never proof of current resolution.
    #[must_use]
    pub const fn review_hypothesis_id(&self) -> Option<Uuid> {
        self.review_hypothesis
    }
    #[must_use]
    pub const fn current(&self) -> Option<&CurrentNativeIdentity> {
        self.current.as_ref()
    }
}

/// Point-in-time report after the native/current-owner transaction completes.
pub struct NativeReviewQualification {
    pub(crate) qualification: ReviewQualification,
    pub(crate) import: Uuid,
    pub(crate) checked_at: ExactTimestamp,
    pub(crate) identities: Vec<CandidateIdentityCheck>,
}
impl NativeReviewQualification {
    #[must_use]
    pub const fn version(&self) -> &'static str {
        "engram.homewalk-current-identity-report/v1"
    }
    #[must_use]
    pub const fn qualification(&self) -> &ReviewQualification {
        &self.qualification
    }
    #[must_use]
    pub const fn import_id(&self) -> Uuid {
        self.import
    }
    #[must_use]
    pub const fn identity_checked_at(&self) -> ExactTimestamp {
        self.checked_at
    }
    #[must_use]
    pub fn identities(&self) -> &[CandidateIdentityCheck] {
        &self.identities
    }
}

pub(crate) fn compose(
    qualification: &mut ReviewQualification,
    candidates: &[engram_core::proto::HomewalkWorldCandidate],
    checks: &[CandidateIdentityCheck],
) {
    for candidate in &mut qualification.candidates {
        let value_endpoint = candidates.iter().find(|c| c.external_candidate_id == candidate.candidate_id)
            .is_none_or(|c| matches!(&c.proposed_value, Some(ProposedValue::ExternalEntityValue(_)))
                || matches!(&c.proposed_value, Some(ProposedValue::CanonicalValue(v)) if matches!(v.value, Some(Value::EntityId(_)))));
        if !value_endpoint
            && checks.iter().any(|c| {
                c.candidate_id() == candidate.candidate_id && c.state == IdentityCheckState::Current
            })
        {
            candidate
                .reasons
                .retain(|r| *r != Reason::IdentityOwnerUnavailable);
        }
    }
}

impl std::fmt::Debug for NativeReviewQualification {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NativeReviewQualification([REDACTED])")
    }
}
