//! Shared deterministic starter-validator result contract.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

/// Stable format version emitted by [`ValidatorResult::canonical_snapshot`].
pub const VALIDATOR_RESULT_CONTRACT_VERSION: u16 = 0;

/// Closed deterministic starter validators shipped by M2-005.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ValidatorKind {
    Schema,
    Signature,
    SourceRegistration,
    Expiry,
    ExactContradiction,
    SimpleTemporal,
}

impl ValidatorKind {
    /// Every M2-005 validator in stable contract order.
    pub const ALL: [Self; 6] = [
        Self::Schema,
        Self::Signature,
        Self::SourceRegistration,
        Self::Expiry,
        Self::ExactContradiction,
        Self::SimpleTemporal,
    ];

    /// Stable machine spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Schema => "SCHEMA",
            Self::Signature => "SIGNATURE",
            Self::SourceRegistration => "SOURCE_REGISTRATION",
            Self::Expiry => "EXPIRY",
            Self::ExactContradiction => "EXACT_CONTRADICTION",
            Self::SimpleTemporal => "SIMPLE_TEMPORAL",
        }
    }

    /// Exact validator implementation version for deterministic replay.
    #[must_use]
    pub const fn version(self) -> &'static str {
        match self {
            Self::Schema => "engram.starter.schema/v0",
            Self::Signature => "engram.starter.signature/v0",
            Self::SourceRegistration => "engram.starter.source-registration/v0",
            Self::Expiry => "engram.starter.expiry/v0",
            Self::ExactContradiction => "engram.starter.exact-contradiction/v0",
            Self::SimpleTemporal => "engram.starter.simple-temporal/v0",
        }
    }
}

/// Closed epistemic outcomes for starter validators.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ValidatorVerdict {
    Support,
    Contradict,
    Unknown,
}

impl ValidatorVerdict {
    /// Every verdict in stable contract order.
    pub const ALL: [Self; 3] = [Self::Support, Self::Contradict, Self::Unknown];

    /// Stable machine spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Support => "SUPPORT",
            Self::Contradict => "CONTRADICT",
            Self::Unknown => "UNKNOWN",
        }
    }
}

/// Closed reason-code catalog for deterministic starter validators.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ReasonCode {
    ClaimSchemaValid,
    ClaimSchemaRejected,
    ClaimSchemaUnavailable,
    SourceSignatureValid,
    SourceSignatureRejected,
    SourceSignatureUnavailable,
    SourceEventMismatch,
    SourcePolicyMatchedLocalCandidate,
    SourceRegistrationEventMismatch,
    SourceRegistrationRejected,
    SourceRegistrationUnavailable,
    ClaimCurrent,
    ClaimNotYetValid,
    ClaimExpired,
    ExplicitContradiction,
    ContradictionValidTimeDisjoint,
    ContradictionInputUnavailable,
    ContradictionEdgeMismatch,
    ContradictionScopeMismatch,
    ContradictionPropositionMismatch,
    ExactPropositionMatch,
    TemporallyDisjointCompatible,
    TemporalOverlapUnresolved,
}

impl ReasonCode {
    /// Every M2-005 reason code in stable catalog order.
    pub const ALL: [Self; 23] = [
        Self::ClaimSchemaValid,
        Self::ClaimSchemaRejected,
        Self::ClaimSchemaUnavailable,
        Self::SourceSignatureValid,
        Self::SourceSignatureRejected,
        Self::SourceSignatureUnavailable,
        Self::SourceEventMismatch,
        Self::SourcePolicyMatchedLocalCandidate,
        Self::SourceRegistrationEventMismatch,
        Self::SourceRegistrationRejected,
        Self::SourceRegistrationUnavailable,
        Self::ClaimCurrent,
        Self::ClaimNotYetValid,
        Self::ClaimExpired,
        Self::ExplicitContradiction,
        Self::ContradictionValidTimeDisjoint,
        Self::ContradictionInputUnavailable,
        Self::ContradictionEdgeMismatch,
        Self::ContradictionScopeMismatch,
        Self::ContradictionPropositionMismatch,
        Self::ExactPropositionMatch,
        Self::TemporallyDisjointCompatible,
        Self::TemporalOverlapUnresolved,
    ];

    /// Stable machine spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClaimSchemaValid => "CLAIM_SCHEMA_VALID",
            Self::ClaimSchemaRejected => "CLAIM_SCHEMA_REJECTED",
            Self::ClaimSchemaUnavailable => "CLAIM_SCHEMA_UNAVAILABLE",
            Self::SourceSignatureValid => "SOURCE_SIGNATURE_VALID",
            Self::SourceSignatureRejected => "SOURCE_SIGNATURE_REJECTED",
            Self::SourceSignatureUnavailable => "SOURCE_SIGNATURE_UNAVAILABLE",
            Self::SourceEventMismatch => "SOURCE_EVENT_MISMATCH",
            Self::SourcePolicyMatchedLocalCandidate => "SOURCE_POLICY_MATCHED_LOCAL_CANDIDATE",
            Self::SourceRegistrationEventMismatch => "SOURCE_REGISTRATION_EVENT_MISMATCH",
            Self::SourceRegistrationRejected => "SOURCE_REGISTRATION_REJECTED",
            Self::SourceRegistrationUnavailable => "SOURCE_REGISTRATION_UNAVAILABLE",
            Self::ClaimCurrent => "CLAIM_CURRENT",
            Self::ClaimNotYetValid => "CLAIM_NOT_YET_VALID",
            Self::ClaimExpired => "CLAIM_EXPIRED",
            Self::ExplicitContradiction => "EXPLICIT_CONTRADICTION",
            Self::ContradictionValidTimeDisjoint => "CONTRADICTION_VALID_TIME_DISJOINT",
            Self::ContradictionInputUnavailable => "CONTRADICTION_INPUT_UNAVAILABLE",
            Self::ContradictionEdgeMismatch => "CONTRADICTION_EDGE_MISMATCH",
            Self::ContradictionScopeMismatch => "CONTRADICTION_SCOPE_MISMATCH",
            Self::ContradictionPropositionMismatch => "CONTRADICTION_PROPOSITION_MISMATCH",
            Self::ExactPropositionMatch => "EXACT_PROPOSITION_MATCH",
            Self::TemporallyDisjointCompatible => "TEMPORALLY_DISJOINT_COMPATIBLE",
            Self::TemporalOverlapUnresolved => "TEMPORAL_OVERLAP_UNRESOLVED",
        }
    }

    /// Validator that exclusively owns this reason code.
    #[must_use]
    pub const fn validator_kind(self) -> ValidatorKind {
        match self {
            Self::ClaimSchemaValid | Self::ClaimSchemaRejected | Self::ClaimSchemaUnavailable => {
                ValidatorKind::Schema
            }
            Self::SourceSignatureValid
            | Self::SourceSignatureRejected
            | Self::SourceSignatureUnavailable
            | Self::SourceEventMismatch => ValidatorKind::Signature,
            Self::SourcePolicyMatchedLocalCandidate
            | Self::SourceRegistrationEventMismatch
            | Self::SourceRegistrationRejected
            | Self::SourceRegistrationUnavailable => ValidatorKind::SourceRegistration,
            Self::ClaimCurrent | Self::ClaimNotYetValid | Self::ClaimExpired => {
                ValidatorKind::Expiry
            }
            Self::ExplicitContradiction
            | Self::ContradictionValidTimeDisjoint
            | Self::ContradictionInputUnavailable
            | Self::ContradictionEdgeMismatch
            | Self::ContradictionScopeMismatch
            | Self::ContradictionPropositionMismatch => ValidatorKind::ExactContradiction,
            Self::ExactPropositionMatch
            | Self::TemporallyDisjointCompatible
            | Self::TemporalOverlapUnresolved => ValidatorKind::SimpleTemporal,
        }
    }

    /// Only epistemic verdict permitted for this typed reason.
    #[must_use]
    pub const fn verdict(self) -> ValidatorVerdict {
        match self {
            Self::ClaimSchemaValid
            | Self::SourceSignatureValid
            | Self::SourcePolicyMatchedLocalCandidate
            | Self::ClaimCurrent
            | Self::ContradictionValidTimeDisjoint
            | Self::ExactPropositionMatch
            | Self::TemporallyDisjointCompatible => ValidatorVerdict::Support,
            Self::ClaimSchemaRejected
            | Self::SourceSignatureRejected
            | Self::SourceEventMismatch
            | Self::SourceRegistrationEventMismatch
            | Self::SourceRegistrationRejected
            | Self::ExplicitContradiction => ValidatorVerdict::Contradict,
            Self::ClaimSchemaUnavailable
            | Self::SourceSignatureUnavailable
            | Self::SourceRegistrationUnavailable
            | Self::ClaimNotYetValid
            | Self::ClaimExpired
            | Self::ContradictionInputUnavailable
            | Self::ContradictionEdgeMismatch
            | Self::ContradictionScopeMismatch
            | Self::ContradictionPropositionMismatch
            | Self::TemporalOverlapUnresolved => ValidatorVerdict::Unknown,
        }
    }
}

/// Invalid construction at the shared starter-validator result seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidatorResultError {
    EmptyReasonCodes,
    ReasonCodeValidatorMismatch,
    ReasonCodeVerdictMismatch,
}

impl Display for ValidatorResultError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyReasonCodes => "validator result has no reason code",
            Self::ReasonCodeValidatorMismatch => {
                "validator result contains a reason code owned by another validator"
            }
            Self::ReasonCodeVerdictMismatch => {
                "validator result verdict does not match every reason code"
            }
        })
    }
}

impl Error for ValidatorResultError {}

/// Versioned deterministic output shared by all starter validators.
#[derive(Clone, Eq, PartialEq)]
pub struct ValidatorResult {
    validator_kind: ValidatorKind,
    verdict: ValidatorVerdict,
    reason_codes: Vec<ReasonCode>,
}

impl ValidatorResult {
    /// Builds the common one-reason result without an impossible error path.
    #[must_use]
    pub(crate) fn single(reason: ReasonCode) -> Self {
        Self {
            validator_kind: reason.validator_kind(),
            verdict: reason.verdict(),
            reason_codes: vec![reason],
        }
    }

    /// Sorts and deduplicates owned reason codes into canonical order.
    ///
    /// # Errors
    ///
    /// Returns [`ValidatorResultError::EmptyReasonCodes`] for an empty result,
    /// [`ValidatorResultError::ReasonCodeValidatorMismatch`] when a reason
    /// belongs to a different validator, or
    /// [`ValidatorResultError::ReasonCodeVerdictMismatch`] when any reason's
    /// closed verdict differs from the result verdict.
    pub fn new(
        validator_kind: ValidatorKind,
        verdict: ValidatorVerdict,
        reason_codes: impl IntoIterator<Item = ReasonCode>,
    ) -> Result<Self, ValidatorResultError> {
        let mut reason_codes = reason_codes.into_iter().collect::<Vec<_>>();
        if reason_codes.is_empty() {
            return Err(ValidatorResultError::EmptyReasonCodes);
        }
        if reason_codes
            .iter()
            .any(|reason| reason.validator_kind() != validator_kind)
        {
            return Err(ValidatorResultError::ReasonCodeValidatorMismatch);
        }
        if reason_codes
            .iter()
            .any(|reason| reason.verdict() != verdict)
        {
            return Err(ValidatorResultError::ReasonCodeVerdictMismatch);
        }
        reason_codes.sort_unstable_by_key(|reason| reason.as_str());
        reason_codes.dedup();
        Ok(Self {
            validator_kind,
            verdict,
            reason_codes,
        })
    }

    /// Stable result-contract format version.
    #[must_use]
    pub const fn contract_version(&self) -> u16 {
        VALIDATOR_RESULT_CONTRACT_VERSION
    }

    /// Validator that produced this result.
    #[must_use]
    pub const fn validator_kind(&self) -> ValidatorKind {
        self.validator_kind
    }

    /// Exact deterministic validator implementation version.
    #[must_use]
    pub const fn validator_version(&self) -> &'static str {
        self.validator_kind.version()
    }

    /// Epistemic outcome, including `UNKNOWN` as a successful evaluation.
    #[must_use]
    pub const fn verdict(&self) -> ValidatorVerdict {
        self.verdict
    }

    /// Non-empty sorted unique typed reasons.
    #[must_use]
    pub fn reason_codes(&self) -> &[ReasonCode] {
        &self.reason_codes
    }

    /// Stable newline-terminated representation for replay and snapshots.
    #[must_use]
    pub fn canonical_snapshot(&self) -> String {
        let mut snapshot = format!(
            "contract_version={}\nvalidator_kind={}\nvalidator_version={}\nverdict={}\nreason_codes=",
            self.contract_version(),
            self.validator_kind().as_str(),
            self.validator_version(),
            self.verdict().as_str(),
        );
        for (index, reason) in self.reason_codes.iter().enumerate() {
            if index != 0 {
                snapshot.push(',');
            }
            snapshot.push_str(reason.as_str());
        }
        snapshot.push('\n');
        snapshot
    }
}

impl Debug for ValidatorResult {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("ValidatorResult([REDACTED])")
    }
}
