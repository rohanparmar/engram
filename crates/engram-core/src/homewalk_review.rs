//! Source-bound review correlation, not an adjudication or authorization permit.

use std::collections::{BTreeMap, BTreeSet};

use prost::Message;
use sha2::{Digest, Sha256};

use crate::homewalk_demo::{decode_review_receipt, require, ContractError};
use crate::homewalk_ingest::{
    decode_candidate_assessment, decode_import_verification, ValidatedVerifiedImportRequest,
};
use crate::homewalk_operations::decode_candidate_batch;
use crate::homewalk_profiles::WorldMemoryProfile;
use crate::proto::{
    HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkReviewReceipt,
    HomewalkSourceSelection,
};

/// Outstanding owner work, not frozen validator-v0 reasons or wire semantics.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum PendingReviewCheck {
    /// Exact wire has not been authenticated by this pure function.
    SourceAuthentication,
    /// Current scope, consent and revocation are not established by payloads.
    CurrentAccess,
    /// A BRIDGE verification assertion does not execute the native verifier.
    NativeVerification,
    /// MODEL/calibration assertions require the canonical model owner.
    ModelQualification,
    /// Identity decisions still need canonical resolution and reversal lineage.
    IdentityResolution,
    /// Selection labels alone cannot establish independent evidence roots.
    EvidenceDerivation,
    /// Clock/frame/quality artifact references are not qualified measurements.
    ClockFrameQuality,
    /// The accepted v1 local profile is explicitly unqualified.
    ProfileQualification,
    /// Identity confirmation is not an explicit predicate teaching attestation.
    TeachingAttestation,
}

/// Complete payload correlations only. No SUPPORT, Claim, permit or qualified
/// profile can be constructed from this value. Fields are immutable by borrow.
pub struct CorrelatedReviews {
    batch: HomewalkCandidateBatch,
    reviews: Vec<(Vec<u8>, HomewalkReviewReceipt)>,
    assessments: Vec<(Vec<u8>, HomewalkCandidateAssessment)>,
    selections: Vec<HomewalkSourceSelection>,
    profile_sha256: [u8; 32],
    pending: BTreeSet<PendingReviewCheck>,
}

impl CorrelatedReviews {
    /// Exact closed candidate contents, retaining separate predicates.
    #[must_use]
    pub const fn batch(&self) -> &HomewalkCandidateBatch {
        &self.batch
    }
    /// All original identity decisions, including REJECT/UNRESOLVED and lineage.
    /// No latest-review selection or canonical identity mutation occurs here.
    #[must_use]
    pub fn reviews(&self) -> &[(Vec<u8>, HomewalkReviewReceipt)] {
        &self.reviews
    }
    /// Each MODEL assessment is a proposal, never an independent observation.
    #[must_use]
    pub fn assessments(&self) -> &[(Vec<u8>, HomewalkCandidateAssessment)] {
        &self.assessments
    }
    /// Distinct exact Event/ordinal selections, NOT an independent root count.
    #[must_use]
    pub fn source_selections(&self) -> &[HomewalkSourceSelection] {
        &self.selections
    }
    /// Exact unqualified profile evaluated here, with no default thresholds.
    #[must_use]
    pub const fn profile_sha256(&self) -> &[u8; 32] {
        &self.profile_sha256
    }
    /// All outstanding work; pure correlation does not discharge owner checks.
    #[must_use]
    pub const fn pending_checks(&self) -> &BTreeSet<PendingReviewCheck> {
        &self.pending
    }
}

/// Check the complete closed payload set. Caller-supplied bytes are untrusted.
///
/// # Errors
/// Rejects absent inputs, invalid contracts and inconsistent exact bindings.
pub fn correlate_reviews(
    request: &ValidatedVerifiedImportRequest,
    payloads: &BTreeMap<Vec<u8>, Vec<u8>>,
    profile: &WorldMemoryProfile,
) -> Result<CorrelatedReviews, ContractError> {
    let outer = request.request();
    let inner = outer
        .import_request
        .as_ref()
        .ok_or(ContractError::InvalidArgument)?;
    let payload = |id: &[u8]| {
        payloads
            .get(id)
            .map(Vec::as_slice)
            .ok_or(ContractError::InvalidArgument)
    };
    // Validate the closed profile BEFORE extracting/re-encoding a nested message.
    // This preserves its exact bytes; the signed Event is never reconstructed.
    let batch_wire = payload(&outer.candidate_batch_event_id)?;
    let batch = decode_candidate_batch(batch_wire)?;
    let batch_hash = Sha256::digest(batch_wire);
    require(
        batch.source_session_id == inner.source_session_id
            && batch.source_package_sha256 == inner.source_package_sha256
            && batch.imported_revision == inner.imported_revision
            && batch_hash.as_slice() == inner.reviewed_candidate_batch_sha256,
        ContractError::DigestConflict,
    )?;
    decode_import_verification(payload(&outer.source_verification_event_id)?, request)?;
    let mut candidates = BTreeMap::new();
    let mut selections = BTreeSet::new();
    for candidate in &batch.candidates {
        for selection in &candidate.source_evidence {
            require(
                inner.source_evidence.contains(selection),
                ContractError::DigestConflict,
            )?;
            selections.insert((selection.event_id.clone(), selection.evidence_ref_ordinal));
        }
        candidates.insert(
            candidate.external_candidate_id.as_str(),
            (candidate, Sha256::digest(candidate.encode_to_vec())),
        );
    }
    let mut assessments = Vec::new();
    let mut assessed = BTreeSet::new();
    for id in &outer.candidate_assessment_event_ids {
        let value = decode_candidate_assessment(payload(id)?)?;
        let (_, hash) = candidates
            .get(value.external_candidate_id.as_str())
            .ok_or(ContractError::DigestConflict)?;
        require(
            value.candidate_batch_event_id == outer.candidate_batch_event_id
                && value.candidate_batch_sha256.as_slice() == batch_hash.as_slice()
                && value.candidate_sha256.as_slice() == hash.as_slice(),
            ContractError::DigestConflict,
        )?;
        assessed.insert(value.external_candidate_id.clone());
        assessments.push((id.clone(), value));
    }
    let mut reviews = Vec::new();
    let mut reviewed = BTreeSet::new();
    for id in &inner.review_receipt_event_ids {
        // One Event cannot serve both an asserted MODEL/source and HUMAN review.
        require(
            inner.source_event_ids.binary_search(id).is_err(),
            ContractError::DigestConflict,
        )?;
        let value = decode_review_receipt(payload(id)?)?;
        let (candidate, hash) = candidates
            .get(value.external_candidate_id.as_str())
            .ok_or(ContractError::DigestConflict)?;
        require(
            value.source_session_id == inner.source_session_id
                && value.source_package_sha256 == inner.source_package_sha256
                && value.imported_revision == inner.imported_revision
                && value.reviewed_candidate_batch_sha256.as_slice() == batch_hash.as_slice()
                && value.candidate_sha256.as_slice() == hash.as_slice()
                && value.source_evidence == candidate.source_evidence,
            ContractError::DigestConflict,
        )?;
        reviewed.insert(value.external_candidate_id.clone());
        reviews.push((id.clone(), value));
    }
    // All-or-none batch correlation; never return a successful prefix.
    require(
        assessed.len() == candidates.len() && reviewed.len() == candidates.len(),
        ContractError::InvalidArgument,
    )?;
    let pending = pending_checks(&batch, profile);
    Ok(CorrelatedReviews {
        batch,
        reviews,
        assessments,
        selections: selections
            .into_iter()
            .map(|(event_id, evidence_ref_ordinal)| HomewalkSourceSelection {
                event_id,
                evidence_ref_ordinal,
            })
            .collect(),
        profile_sha256: *profile.sha256(),
        pending,
    })
}

fn pending_checks(
    batch: &HomewalkCandidateBatch,
    profile: &WorldMemoryProfile,
) -> BTreeSet<PendingReviewCheck> {
    let mut pending = BTreeSet::from([
        PendingReviewCheck::SourceAuthentication,
        PendingReviewCheck::CurrentAccess,
        PendingReviewCheck::NativeVerification,
        PendingReviewCheck::ModelQualification,
        PendingReviewCheck::IdentityResolution,
        PendingReviewCheck::EvidenceDerivation,
        PendingReviewCheck::ClockFrameQuality,
    ]);
    if profile.missing_qualification() {
        pending.insert(PendingReviewCheck::ProfileQualification);
    }
    if batch
        .candidates
        .iter()
        .any(|c| matches!(c.predicate.as_str(), "owned_by" | "normal_location"))
    {
        pending.insert(PendingReviewCheck::TeachingAttestation);
    }
    pending
}
