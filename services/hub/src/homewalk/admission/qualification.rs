//! Current-scope deterministic checks, not source/Claim/action permissions.

pub(crate) mod evidence;
pub(crate) mod identity;
mod inputs;
mod measurement;
mod profiles;
pub use evidence::EvidenceDependencyRoot;
pub use profiles::{MeasurementProfile, RetainedMeasurementArtifact};

use engram_core::claim::{ExactTimestamp, WorldValidInterval};
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{HomewalkWorldCandidate, Scope, TimeInterval};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_validators::homewalk_demo::{validate_time, validate_type, Reason, Verdict};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use tokio_postgres::{IsolationLevel, Transaction};

use super::imports::ImportEvidenceVerifier;
use super::review::{recheck_review_controller, resolve_reviews_in_transaction, RetainedReviews};
use super::{
    CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore, LocalHomewalkContext,
};
use crate::events::scope_transaction;
use crate::homewalk::identities::NormalizedIdentityEvidence;

/// Exact owner-admitted measurement source. Numeric checks remain separate reasons;
/// these coordinates are not observation qualification or a reusable permission.
pub struct RetainedMeasurementSource {
    event_id: uuid::Uuid,
    actor_id: uuid::Uuid,
    measurement: engram_core::proto::HomewalkObservationMeasurement,
}
impl RetainedMeasurementSource {
    #[must_use]
    pub const fn event_id(&self) -> uuid::Uuid {
        self.event_id
    }
    #[must_use]
    pub const fn actor_id(&self) -> uuid::Uuid {
        self.actor_id
    }
    #[must_use]
    pub const fn measurement(&self) -> &engram_core::proto::HomewalkObservationMeasurement {
        &self.measurement
    }
}

/// Per-candidate check results. Unknown reasons are first-class retained facts.
pub struct CandidateQualification {
    candidate_id: String,
    reasons: Vec<Reason>,
    dependency_roots: Vec<EvidenceDependencyRoot>,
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
    /// Exact raw-message identities, never model output or independent-frame counts.
    #[must_use]
    pub fn dependency_roots(&self) -> &[EvidenceDependencyRoot] {
        &self.dependency_roots
    }
    /// Complete conservative result; a successful named check cannot hide UNKNOWN.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        if self
            .reasons
            .iter()
            .any(|reason| reason.verdict() == Verdict::Contradict)
        {
            Verdict::Contradict
        } else if self
            .reasons
            .iter()
            .any(|reason| reason.verdict() == Verdict::Unknown)
        {
            Verdict::Unknown
        } else {
            Verdict::Support
        }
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
    normalized_evidence: Option<NormalizedIdentityEvidence>,
    measurement_sources: Vec<RetainedMeasurementSource>,
}

impl ReviewQualification {
    /// Exact correlated inputs; absent uncertainty must remain absent.
    #[must_use]
    pub fn measurement_sources(&self) -> &[RetainedMeasurementSource] {
        &self.measurement_sources
    }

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
    /// Canonical evidence IDs for same-transaction owner composition; not access.
    #[must_use]
    pub fn normalized_evidence(&self) -> Option<&NormalizedIdentityEvidence> {
        self.normalized_evidence.as_ref()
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
        self.qualify_reviews_configured(secret, wire, profile, at, None)
            .await
    }

    /// Apply explicitly configured measurements and separate HUMAN teaching.
    /// Configuration is supplied by trusted local startup, never an HTTP body.
    /// # Errors
    /// Denies missing current access, invalid retained bindings and storage failure.
    pub async fn qualify_reviews_with_measurements(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
        profile: &WorldMemoryProfile,
        at: ExactTimestamp,
        measurements: &MeasurementProfile,
    ) -> Result<ReviewQualification, Error> {
        self.qualify_reviews_configured(secret, wire, profile, at, Some(measurements))
            .await
    }

    async fn qualify_reviews_configured(
        &mut self,
        secret: &CapabilitySecret,
        wire: &[u8],
        profile: &WorldMemoryProfile,
        at: ExactTimestamp,
        measurements: Option<&MeasurementProfile>,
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
                measurements,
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
    pub(crate) measurements: Option<&'a MeasurementProfile>,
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
        measurements,
    } = inputs;
    let retained =
        resolve_reviews_in_transaction(tx, context, admission, policy, secret, wire, profile)
            .await?;
    let source_checks = evidence::normalize(tx, context, &retained, evidence).await?;
    let result = assemble_qualification(
        context,
        policy,
        &retained,
        source_checks,
        profile,
        at,
        measurements,
    )?;
    recheck_review_controller(tx, context, policy, secret).await?;
    Ok((retained, result))
}

pub(crate) fn assemble_qualification(
    context: &LocalHomewalkContext,
    policy: &SourceAdmissionPolicySnapshot,
    retained: &RetainedReviews,
    source_checks: evidence::QualifiedEvidence,
    profile: &WorldMemoryProfile,
    at: ExactTimestamp,
    measurements: Option<&MeasurementProfile>,
) -> Result<ReviewQualification, Error> {
    let scope = Scope {
        tenant_id: context.tenant_id().as_bytes().to_vec(),
        site_id: context.site_id().as_bytes().to_vec(),
        purpose: context.purpose().into(),
        privacy_class: context.privacy_class() as i32,
        ..Default::default()
    };
    let bound = inputs::BoundInputs::from_sources(retained, retained.events(), &scope)?;
    let candidates = retained
        .correlation()
        .batch()
        .candidates
        .iter()
        .map(|candidate| {
            let mut result = evaluate_candidate(candidate, retained, &source_checks, at, profile);
            if let Ok(result) = &mut result {
                if matches!(candidate.predicate.as_str(), "owned_by" | "normal_location") {
                    result
                        .reasons
                        .push(teaching_reason(&bound, candidate, &source_checks));
                } else {
                    result.reasons.extend(measurement::evaluate(
                        candidate,
                        &bound,
                        &source_checks,
                        measurements,
                        at,
                    )?);
                }
            }
            result
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ReviewQualification {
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
        scope,
        producer_namespace: context.producer_namespace().into(),
        source_profile_sha256: *context.profile_sha256(),
        normalized_evidence: source_checks.normalized,
        measurement_sources: bound.measurements.into_values().flatten().collect(),
    })
}

fn evaluate_candidate(
    candidate: &HomewalkWorldCandidate,
    retained: &RetainedReviews,
    sources: &evidence::QualifiedEvidence,
    at: ExactTimestamp,
    profile: &WorldMemoryProfile,
) -> Result<CandidateQualification, Error> {
    let valid = interval(
        candidate
            .world_valid_time
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?,
    )?;
    let mut reasons = vec![
        Reason::SourceAdmitted,
        validate_type(candidate),
        validate_time(valid, at),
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
    reasons.push(sources.reason);
    Ok(CandidateQualification {
        candidate_id: candidate.external_candidate_id.clone(),
        reasons,
        dependency_roots: sources.roots(&candidate.source_evidence),
    })
}

fn teaching_reason(
    inputs: &inputs::BoundInputs,
    candidate: &HomewalkWorldCandidate,
    sources: &evidence::QualifiedEvidence,
) -> Reason {
    let Some(teachings) = inputs.teachings.get(&candidate.external_candidate_id) else {
        return Reason::TeachingInputUnavailable;
    };
    if teachings
        .iter()
        .any(|teaching| !teaching.supersedes_teaching_event_id.is_empty())
    {
        return Reason::TeachingLineageUnavailable;
    }
    if sources.normalized.is_none() {
        return Reason::TeachingInputUnavailable;
    }
    // Exact matched assertions are not additional independent source roots.
    Reason::TeachingConfirmed
}

fn interval(value: &TimeInterval) -> Result<WorldValidInterval, Error> {
    WorldValidInterval::new(
        timestamp(value.start.as_ref().ok_or(Error::InvalidEnvelope)?)?,
        value.end.as_ref().map(timestamp).transpose()?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}

fn timestamp(value: &prost_types::Timestamp) -> Result<ExactTimestamp, Error> {
    ExactTimestamp::new(
        value.seconds,
        u32::try_from(value.nanos).map_err(|_| Error::InvalidEnvelope)?,
    )
    .map_err(|_| Error::InvalidEnvelope)
}
