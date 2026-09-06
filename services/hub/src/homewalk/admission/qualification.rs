//! Current-scope deterministic checks, not source/Claim/action permissions.

use engram_core::claim::{ExactTimestamp, WorldValidInterval};
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{HomewalkSourceSelection, HomewalkWorldCandidate, Scope};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_validators::homewalk_demo::{validate_time, validate_type, Reason};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::Duration;
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::imports::ImportEvidenceVerifier;
use super::review::{recheck_review_controller, resolve_reviews_in_transaction, RetainedReviews};
use super::{
    CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore, LocalHomewalkContext,
};
use crate::events::scope_transaction;
use crate::evidence::EvidenceCatalogError;

/// Per-candidate check results. Unknown reasons are first-class retained facts.
pub struct CandidateQualification {
    candidate_id: String,
    reasons: Vec<Reason>,
}

impl CandidateQualification {
    #[must_use]
    pub fn candidate_id(&self) -> &str {
        &self.candidate_id
    }
    #[must_use]
    pub fn reasons(&self) -> &[Reason] {
        &self.reasons
    }
}

/// A point-in-time report, not a reusable access or projection capability.
pub struct ReviewQualification {
    candidates: Vec<CandidateQualification>,
    request_sha256: [u8; 32],
    profile_sha256: [u8; 32],
    policy_sha256: [u8; 32],
    source_wire_sha256: BTreeMap<Vec<u8>, [u8; 32]>,
    evaluated_at: ExactTimestamp,
    scope: Scope,
    producer_namespace: String,
    source_profile_sha256: [u8; 32],
}

impl ReviewQualification {
    #[must_use]
    pub fn candidates(&self) -> &[CandidateQualification] {
        &self.candidates
    }
    #[must_use]
    pub const fn request_sha256(&self) -> &[u8; 32] {
        &self.request_sha256
    }
    #[must_use]
    pub const fn profile_sha256(&self) -> &[u8; 32] {
        &self.profile_sha256
    }
    #[must_use]
    pub const fn policy_sha256(&self) -> &[u8; 32] {
        &self.policy_sha256
    }
    #[must_use]
    pub const fn evaluated_at(&self) -> ExactTimestamp {
        self.evaluated_at
    }
    #[must_use]
    pub fn source_wire_sha256(&self) -> &BTreeMap<Vec<u8>, [u8; 32]> {
        &self.source_wire_sha256
    }
    #[must_use]
    pub const fn scope(&self) -> &Scope {
        &self.scope
    }
    #[must_use]
    pub fn producer_namespace(&self) -> &str {
        &self.producer_namespace
    }
    #[must_use]
    pub const fn source_profile_sha256(&self) -> &[u8; 32] {
        &self.source_profile_sha256
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Evaluate exact admitted candidates under current controller access.
    /// # Errors
    /// Denies invalid sources, stale grants and unavailable scope owners.
    pub async fn qualify_reviews(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
        profile: &WorldMemoryProfile,
        at: ExactTimestamp,
    ) -> Result<ReviewQualification, Error> {
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(
            &tx,
            &self
                .context
                .event_context(self.context.operator_actor_id())?,
        )
        .await
        .map_err(|_| Error::Database)?;
        let policy = self
            .ledger
            .local_candidate
            .as_ref()
            .ok_or(Error::InvalidConfiguration)?;
        let (_, result) = qualify_reviews_in_transaction(
            &tx,
            &self.context,
            &self.ledger.schema_admission,
            policy,
            secret,
            QualificationInputs {
                wire,
                profile,
                at,
                evidence: self.evidence.as_deref(),
            },
        )
        .await?;
        tx.commit().await.map_err(|_| Error::Database)?;
        Ok(result)
    }
}

pub(crate) struct QualificationInputs<'a> {
    pub(crate) wire: &'a [u8],
    pub(crate) profile: &'a WorldMemoryProfile,
    pub(crate) at: ExactTimestamp,
    pub(crate) evidence: Option<&'a dyn ImportEvidenceVerifier>,
}

/// Caller owns READ COMMITTED scope and transaction completion. Both current
/// source policy and controller are checked here; later effects must recheck
/// again immediately before their own commit. No source gate may be skipped.
pub(crate) async fn qualify_reviews_in_transaction(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    admission: &SchemaAdmission<'_>,
    policy: &SourceAdmissionPolicySnapshot,
    secret: &CapabilitySecret,
    inputs: QualificationInputs<'_>,
) -> Result<(RetainedReviews, ReviewQualification), Error> {
    let QualificationInputs {
        wire,
        profile,
        at,
        evidence,
    } = inputs;
    let retained =
        resolve_reviews_in_transaction(tx, context, admission, policy, secret, wire, profile)
            .await?;
    let source_checks = match evidence {
        Some(verifier) => {
            tokio::time::timeout(Duration::from_secs(10), source_checks(verifier, &retained))
                .await
                .unwrap_or_else(|_| Ok(BTreeMap::new()))?
        }
        None => BTreeMap::new(),
    };
    let candidates = retained
        .correlation()
        .batch()
        .candidates
        .iter()
        .map(|candidate| evaluate_candidate(candidate, &retained, &source_checks, at, profile))
        .collect::<Result<Vec<_>, _>>()?;
    let result = ReviewQualification {
        candidates,
        request_sha256: *retained.request().request_sha256(),
        profile_sha256: *profile.sha256(),
        policy_sha256: *policy.sha256(),
        source_wire_sha256: retained
            .exact_sources()
            .iter()
            .map(|(id, wire)| (id.clone(), Sha256::digest(wire).into()))
            .collect(),
        evaluated_at: at,
        scope: Scope {
            tenant_id: context.tenant_id().as_bytes().to_vec(),
            site_id: context.site_id().as_bytes().to_vec(),
            purpose: context.purpose().into(),
            privacy_class: context.privacy_class() as i32,
            ..Default::default()
        },
        producer_namespace: context.producer_namespace().into(),
        source_profile_sha256: *context.profile_sha256(),
    };
    recheck_review_controller(tx, context, policy, secret).await?;
    Ok((retained, result))
}

type SelectionKey = (Vec<u8>, u32);

fn selection_key(selection: &HomewalkSourceSelection) -> Result<SelectionKey, Error> {
    Ok((
        selection.event_id.clone(),
        selection
            .evidence_ref_ordinal
            .ok_or(Error::InvalidEnvelope)?,
    ))
}

async fn source_checks(
    verifier: &dyn ImportEvidenceVerifier,
    retained: &RetainedReviews,
) -> Result<BTreeMap<SelectionKey, Reason>, Error> {
    let mut checks = BTreeMap::new();
    for selection in retained.correlation().source_selections() {
        let (id, ordinal) = selection_key(selection)?;
        let wire = retained
            .exact_sources()
            .get(&id)
            .ok_or(Error::AccessDenied)?;
        let result = verifier
            .verify(
                Uuid::from_slice(&id).map_err(|_| Error::InvalidEnvelope)?,
                ordinal as usize,
                wire,
            )
            .await;
        let reason = match result {
            Ok(_) => Reason::SourceEvidenceVerified,
            Err(
                EvidenceCatalogError::PolicyDenied
                | EvidenceCatalogError::InvalidCapability
                | EvidenceCatalogError::InvalidContext
                | EvidenceCatalogError::ScopeMismatch,
            ) => return Err(Error::AccessDenied),
            Err(
                EvidenceCatalogError::ContentChanged
                | EvidenceCatalogError::Corrupt
                | EvidenceCatalogError::CatalogConflict,
            ) => Reason::SourceEvidenceCorrupt,
            Err(_) => Reason::SourceEvidenceUnavailable,
        };
        checks.insert((id, ordinal), reason);
    }
    Ok(checks)
}

fn evaluate_candidate(
    candidate: &HomewalkWorldCandidate,
    retained: &RetainedReviews,
    sources: &BTreeMap<SelectionKey, Reason>,
    at: ExactTimestamp,
    profile: &WorldMemoryProfile,
) -> Result<CandidateQualification, Error> {
    let interval = candidate
        .world_valid_time
        .as_ref()
        .ok_or(Error::InvalidEnvelope)?;
    let start = timestamp(interval.start.as_ref().ok_or(Error::InvalidEnvelope)?)?;
    let end = interval.end.as_ref().map(timestamp).transpose()?;
    let valid = WorldValidInterval::new(start, end).map_err(|_| Error::InvalidEnvelope)?;
    let mut reasons = vec![
        Reason::SourceAdmitted,
        validate_type(candidate),
        validate_time(valid, at),
        Reason::ClockInputUnavailable,
        Reason::GeometryInputUnavailable,
        Reason::NativeQualificationUnavailable,
        Reason::ModelQualificationUnavailable,
    ];
    if profile.missing_qualification() {
        reasons.push(Reason::ProfileQualificationUnavailable);
    }
    let reviews: Vec<_> = retained
        .correlation()
        .reviews()
        .iter()
        .filter(|(_, review)| review.external_candidate_id == candidate.external_candidate_id)
        .collect();
    reasons.push(if reviews.iter().any(|(_, r)| r.decision == 3) {
        Reason::IdentityRejected
    } else if reviews.iter().any(|(_, r)| r.decision == 4) {
        Reason::IdentityUnresolved
    } else {
        Reason::IdentityOwnerUnavailable
    });
    if matches!(candidate.predicate.as_str(), "owned_by" | "normal_location") {
        reasons.push(Reason::TeachingInputUnavailable);
    }
    for source in &candidate.source_evidence {
        let reason = sources
            .get(&selection_key(source)?)
            .copied()
            .unwrap_or(Reason::SourceEvidenceUnavailable);
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    Ok(CandidateQualification {
        candidate_id: candidate.external_candidate_id.clone(),
        reasons,
    })
}

fn timestamp(value: &prost_types::Timestamp) -> Result<ExactTimestamp, Error> {
    ExactTimestamp::new(
        value.seconds,
        u32::try_from(value.nanos).map_err(|_| Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}
