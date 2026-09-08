//! Post-commit adapter for one bounded `owned_by` correction projection.

use std::fmt::{self, Debug, Formatter};
use std::future::Future;

use engram_core::claim::{ExactTimestamp, Predicate, WorldValidInterval};
use engram_core::claim_edge::EdgeId;
use engram_core::entity::{ClaimId, EntityId};
use engram_hub::claims::ClaimStoreContext;
use engram_hub::corrections::{
    CorrectionError, CorrectionProjectionFuture, CorrectionProjectionRequest,
    CorrectionProjectionStatus, CorrectionProjector,
};
use engram_state::starter::{BoundValidatorResult, StarterProfile, StarterProjectionTarget};

use crate::{
    PostgresProjectionRepository, ProjectKeyOutcome, ProjectKeyRequest, ProjectionError,
    ProjectionRepository, MAX_BOUND_VALIDATOR_RESULTS,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct CorrectionProjectionExpectation {
    target_claim_id: ClaimId,
    new_claim_id: ClaimId,
    corrects_edge_id: EdgeId,
    corrected_valid_time: WorldValidInterval,
}

impl CorrectionProjectionExpectation {
    const fn new(
        target_claim_id: ClaimId,
        new_claim_id: ClaimId,
        corrects_edge_id: EdgeId,
        corrected_valid_time: WorldValidInterval,
    ) -> Self {
        Self {
            target_claim_id,
            new_claim_id,
            corrects_edge_id,
            corrected_valid_time,
        }
    }

    pub(crate) const fn target_claim_id(self) -> ClaimId {
        self.target_claim_id
    }

    pub(crate) const fn new_claim_id(self) -> ClaimId {
        self.new_claim_id
    }

    pub(crate) const fn corrects_edge_id(self) -> EdgeId {
        self.corrects_edge_id
    }

    pub(crate) const fn corrected_valid_time(self) -> WorldValidInterval {
        self.corrected_valid_time
    }
}

impl Debug for CorrectionProjectionExpectation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CorrectionProjectionExpectation([REDACTED])")
    }
}

pub(crate) struct CommittedCorrection {
    expectation: CorrectionProjectionExpectation,
    corrected_owner: EntityId,
    corrected_value_protobuf: Vec<u8>,
    corrected_value_sha256: [u8; 32],
}

impl CommittedCorrection {
    pub(crate) const fn new(
        expectation: CorrectionProjectionExpectation,
        corrected_owner: EntityId,
        corrected_value_protobuf: Vec<u8>,
        corrected_value_sha256: [u8; 32],
    ) -> Self {
        Self {
            expectation,
            corrected_owner,
            corrected_value_protobuf,
            corrected_value_sha256,
        }
    }

    pub(crate) const fn expectation(&self) -> CorrectionProjectionExpectation {
        self.expectation
    }

    pub(crate) const fn corrected_owner(&self) -> EntityId {
        self.corrected_owner
    }

    pub(crate) fn corrected_value_protobuf(&self) -> &[u8] {
        &self.corrected_value_protobuf
    }

    pub(crate) const fn corrected_value_sha256(&self) -> &[u8; 32] {
        &self.corrected_value_sha256
    }
}

/// Package-local durable load/observation seam. The concrete adapter uses
/// fresh scoped transactions around the projection commit; tests substitute
/// an in-memory adapter to prove the propagation-state ordering contract.
pub(crate) trait CorrectionProjectionBackend: ProjectionRepository + Send {
    fn load_committed_correction<'a>(
        &'a mut self,
        context: &'a ClaimStoreContext,
        target: &'a StarterProjectionTarget,
        expectation: CorrectionProjectionExpectation,
    ) -> impl Future<Output = Result<CommittedCorrection, ProjectionError>> + Send + 'a;

    fn observe_current_correction<'a>(
        &'a mut self,
        context: &'a ClaimStoreContext,
        target: &'a StarterProjectionTarget,
        outcome: &'a ProjectKeyOutcome,
        committed: &'a CommittedCorrection,
    ) -> impl Future<Output = Result<bool, ProjectionError>> + Send + 'a;
}

/// Concrete post-commit projector with explicit trusted validator inputs.
///
/// This adapter has no validator-result loader. The caller must supply the
/// complete trusted batch for the exact evaluation time. It reports
/// `PROJECTED` only after a fresh scoped read observes the committed corrected
/// value, supporting Claim, and exact `CORRECTS` edge at the durable current
/// revision.
pub struct PostgresCorrectionProjector {
    repository: PostgresProjectionRepository,
    evaluated_at: ExactTimestamp,
    validator_results: Vec<BoundValidatorResult>,
}

impl PostgresCorrectionProjector {
    /// Binds one `PostgreSQL` projection adapter to an explicit evaluation time
    /// and trusted validator-result batch.
    ///
    /// # Errors
    ///
    /// Rejects an over-budget batch or a result evaluated at another time.
    pub fn new(
        repository: PostgresProjectionRepository,
        evaluated_at: ExactTimestamp,
        validator_results: Vec<BoundValidatorResult>,
    ) -> Result<Self, ProjectionError> {
        if validator_results.len() > MAX_BOUND_VALIDATOR_RESULTS {
            return Err(ProjectionError::InputLimitExceeded);
        }
        if validator_results
            .iter()
            .any(|result| result.evaluated_at() != evaluated_at)
        {
            return Err(ProjectionError::InvalidRequest);
        }
        Ok(Self {
            repository,
            evaluated_at,
            validator_results,
        })
    }
}

impl CorrectionProjector for PostgresCorrectionProjector {
    fn project(&mut self, request: CorrectionProjectionRequest) -> CorrectionProjectionFuture<'_> {
        let target = StarterProjectionTarget::new(
            request.subject(),
            Predicate::new("owned_by").expect("the bounded correction predicate is valid"),
            request.scope().clone(),
            StarterProfile::OwnedByV1,
            self.evaluated_at,
        );
        let expectation = CorrectionProjectionExpectation::new(
            request.target_claim_id(),
            request.new_claim_id(),
            request.corrects_edge_id(),
            request.corrected_valid_time(),
        );
        let projection_request = ProjectKeyRequest::new(
            request.context().clone(),
            target,
            self.validator_results.clone(),
        );
        Box::pin(async move {
            let projection_request = projection_request.map_err(map_projection_error)?;
            project_with_postcondition(&mut self.repository, projection_request, expectation)
                .await
                .map_err(map_projection_error)
        })
    }
}

impl Debug for PostgresCorrectionProjector {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PostgresCorrectionProjector")
            .field("repository", &"[REDACTED]")
            .field("evaluated_at", &"[REDACTED]")
            .field("validator_result_count", &self.validator_results.len())
            .finish()
    }
}

async fn project_with_postcondition<B>(
    backend: &mut B,
    request: ProjectKeyRequest,
    expectation: CorrectionProjectionExpectation,
) -> Result<CorrectionProjectionStatus, ProjectionError>
where
    B: CorrectionProjectionBackend,
{
    let context = request.context().clone();
    let target = request.target().clone();
    let committed = backend
        .load_committed_correction(&context, &target, expectation)
        .await?;
    let outcome = backend.project_key(request).await?;
    if backend
        .observe_current_correction(&context, &target, &outcome, &committed)
        .await?
    {
        Ok(CorrectionProjectionStatus::Projected)
    } else {
        Ok(CorrectionProjectionStatus::AcceptedPendingProjection)
    }
}

const fn map_projection_error(error: ProjectionError) -> CorrectionError {
    match error {
        ProjectionError::InvalidRequest | ProjectionError::InputLimitExceeded => {
            CorrectionError::InvalidRequest
        }
        ProjectionError::NotFound => CorrectionError::NotFound,
        ProjectionError::Conflict => CorrectionError::Conflict,
        ProjectionError::Database => CorrectionError::Database,
        ProjectionError::IneligibleValidatorInput
        | ProjectionError::SourceQualificationRequired
        | ProjectionError::AmbiguousHomewalkSource
        | ProjectionError::Adjudication
        | ProjectionError::InvalidStoredState => CorrectionError::InvalidStoredState,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engram_core::claim::{ClaimScope, PrivacyClass, ScopeDimensions, ScopeId, Sha256Digest};
    use engram_core::entity::{ScopeValue, SiteId};
    use uuid::Uuid;

    #[test]
    fn projected_requires_load_projection_and_exact_current_observation() {
        for (observed, expected_status) in [
            (false, CorrectionProjectionStatus::AcceptedPendingProjection),
            (true, CorrectionProjectionStatus::Projected),
        ] {
            let expectation = expectation();
            let mut backend = FakeBackend::new(observed, expectation);
            let status = tokio::runtime::Builder::new_current_thread()
                .build()
                .expect("current-thread runtime")
                .block_on(project_with_postcondition(
                    &mut backend,
                    projection_request(),
                    expectation,
                ))
                .expect("fake backend remains available");

            assert_eq!(status, expected_status);
            assert_eq!(backend.operations, ["load", "project", "observe"]);
        }
    }

    struct FakeBackend {
        observed: bool,
        expectation: CorrectionProjectionExpectation,
        operations: Vec<&'static str>,
    }

    impl FakeBackend {
        fn new(observed: bool, expectation: CorrectionProjectionExpectation) -> Self {
            Self {
                observed,
                expectation,
                operations: Vec::new(),
            }
        }
    }

    impl ProjectionRepository for FakeBackend {
        fn project_key(
            &mut self,
            _request: ProjectKeyRequest,
        ) -> impl Future<Output = Result<ProjectKeyOutcome, ProjectionError>> + Send {
            self.operations.push("project");
            let outcome = ProjectKeyOutcome::new(
                crate::ProjectKeyStatus::Changed,
                uuid(20),
                uuid(21),
                2,
                [22; 32],
            );
            async move { Ok(outcome) }
        }
    }

    impl CorrectionProjectionBackend for FakeBackend {
        async fn load_committed_correction(
            &mut self,
            _context: &ClaimStoreContext,
            _target: &StarterProjectionTarget,
            expectation: CorrectionProjectionExpectation,
        ) -> Result<CommittedCorrection, ProjectionError> {
            self.operations.push("load");
            assert_eq!(expectation, self.expectation);
            Ok(CommittedCorrection::new(
                expectation,
                entity_id(30),
                vec![31],
                Sha256Digest::digest(&[31]).into_bytes(),
            ))
        }

        async fn observe_current_correction(
            &mut self,
            _context: &ClaimStoreContext,
            _target: &StarterProjectionTarget,
            outcome: &ProjectKeyOutcome,
            committed: &CommittedCorrection,
        ) -> Result<bool, ProjectionError> {
            self.operations.push("observe");
            assert_eq!(committed.expectation(), self.expectation);
            assert_eq!(outcome.projection_revision(), 2);
            Ok(self.observed)
        }
    }

    fn projection_request() -> ProjectKeyRequest {
        let tenant = scope_id(1);
        let site = site_id(2);
        let context = ClaimStoreContext::new(uuid(1), uuid(2), uuid(3), "household")
            .expect("authenticated context");
        let scope = ClaimScope::new(
            site,
            ScopeDimensions::new(tenant, None, None, None, None, None),
            ScopeValue::new("household").expect("purpose"),
            None,
            Vec::new(),
            PrivacyClass::SiteInternal,
        )
        .expect("scope");
        let target = StarterProjectionTarget::new(
            entity_id(4),
            Predicate::new("owned_by").expect("predicate"),
            scope,
            StarterProfile::OwnedByV1,
            ExactTimestamp::new(1_700_000_000, 123).expect("timestamp"),
        );
        ProjectKeyRequest::new(context, target, Vec::new()).expect("projection request")
    }

    fn expectation() -> CorrectionProjectionExpectation {
        CorrectionProjectionExpectation::new(
            claim_id(5),
            claim_id(6),
            edge_id(7),
            engram_core::claim::WorldValidInterval::new(
                ExactTimestamp::new(1_699_999_000, 0).expect("timestamp"),
                None,
            )
            .expect("valid interval"),
        )
    }

    fn uuid(seed: u8) -> Uuid {
        Uuid::from_bytes(uuid_bytes(seed))
    }

    const fn uuid_bytes(seed: u8) -> [u8; 16] {
        let mut bytes = [0_u8; 16];
        bytes[0] = seed;
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes
    }

    fn claim_id(seed: u8) -> ClaimId {
        ClaimId::from_bytes(uuid_bytes(seed)).expect("Claim UUIDv7")
    }

    fn edge_id(seed: u8) -> EdgeId {
        EdgeId::from_bytes(uuid_bytes(seed)).expect("Edge UUIDv7")
    }

    fn entity_id(seed: u8) -> EntityId {
        EntityId::from_bytes(uuid_bytes(seed)).expect("Entity UUIDv7")
    }

    fn scope_id(seed: u8) -> ScopeId {
        ScopeId::from_bytes(uuid_bytes(seed)).expect("Scope UUIDv7")
    }

    fn site_id(seed: u8) -> SiteId {
        SiteId::from_bytes(uuid_bytes(seed)).expect("Site UUIDv7")
    }
}
