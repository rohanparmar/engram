//! Deterministic source-integrity validators for immutable Claims.

use engram_core::claim::Claim;
use engram_core::signature::{IntegrityError, IntegrityVerifiedEventEnvelope};
use engram_core::source_admission::{SourceAdmissionError, SourcePolicyMatchedEventEnvelope};

use crate::contract::{ReasonCode, ValidatorResult};

/// Classifies the available cryptographic-integrity result for a Claim's source Event.
///
/// A successful receipt supports only signature validity for the exact Event bound by
/// Claim provenance. It does not establish source registration, truth, or Authority.
#[must_use]
pub fn validate_source_signature(
    claim: &Claim,
    verification: Option<Result<&IntegrityVerifiedEventEnvelope, IntegrityError>>,
) -> ValidatorResult {
    match verification {
        None => ValidatorResult::single(ReasonCode::SourceSignatureUnavailable),
        Some(Err(_)) => ValidatorResult::single(ReasonCode::SourceSignatureRejected),
        Some(Ok(verified)) if source_event_matches(claim, &verified.event().event_id) => {
            ValidatorResult::single(ReasonCode::SourceSignatureValid)
        }
        Some(Ok(_)) => ValidatorResult::single(ReasonCode::SourceEventMismatch),
    }
}

/// Classifies the available source-policy match for a Claim's source Event.
///
/// `SOURCE_POLICY_MATCHED_LOCAL_CANDIDATE` proves a match against one immutable
/// snapshot only. It does **not** prove that the registration is active or current,
/// grant ledger eligibility or truth, or confer physical-action Authority.
#[must_use]
pub fn validate_source_registration(
    claim: &Claim,
    registration: Option<Result<&SourcePolicyMatchedEventEnvelope, SourceAdmissionError>>,
) -> ValidatorResult {
    match registration {
        None => ValidatorResult::single(ReasonCode::SourceRegistrationUnavailable),
        Some(Err(_)) => ValidatorResult::single(ReasonCode::SourceRegistrationRejected),
        Some(Ok(matched)) if source_event_matches(claim, &matched.event().event_id) => {
            ValidatorResult::single(ReasonCode::SourcePolicyMatchedLocalCandidate)
        }
        Some(Ok(_)) => ValidatorResult::single(ReasonCode::SourceRegistrationEventMismatch),
    }
}

fn source_event_matches(claim: &Claim, event_id: &[u8]) -> bool {
    claim.provenance().source_event_id().as_bytes().as_slice() == event_id
}
