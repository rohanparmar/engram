#![forbid(unsafe_code)]

//! One bounded, transaction-owned belief-projection seam.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::future::Future;

use engram_hub::claims::ClaimStoreContext;
use engram_state::starter::{BoundValidatorResult, StarterProjectionTarget};
use uuid::Uuid;

mod correction;
mod postgres;
mod rebuild;
mod rebuild_postgres;

pub use correction::PostgresCorrectionProjector;
pub use postgres::PostgresProjectionRepository;
pub use rebuild::{
    verify_signed_report, verify_signed_report_wire, verify_signed_report_wire_for,
    DivergedRebuildReport, DivergenceKind, DivergentBelief, RebuildDisposition, RebuildError,
    RebuildPoint, RebuildReport, RebuildRequest, SignedRebuildReport, VerifiedRebuildReport,
    VerifiedSignedRebuildReceipt,
};
pub use rebuild_postgres::{
    read_world_memory, read_world_memory_diff, rebuild_beliefs, VerifiedWorldRevision,
    WorldDiffRequest, WorldDiffResult, WorldReadEntry, WorldReadRequest, WorldReadResult,
};

/// Maximum trusted validator results accepted by one explicit projection.
pub const MAX_BOUND_VALIDATOR_RESULTS: usize = 4_096;
/// Maximum canonical Claims buffered for one exact scoped belief key.
pub const MAX_CLAIMS_PER_KEY: usize = 256;
/// Maximum direct canonical-v1 lineage Edges buffered for one projection.
pub const MAX_LINEAGE_EDGES_PER_KEY: usize = 1_024;
/// Exact migration cap for one collision-safe stable Belief key encoding.
const MAX_STABLE_BELIEF_KEY_BYTES: usize = 1_024;

/// One authenticated, bounded request to project an exact belief key.
#[derive(Clone)]
pub struct ProjectKeyRequest {
    context: ClaimStoreContext,
    target: StarterProjectionTarget,
    validator_results: Vec<BoundValidatorResult>,
}

impl ProjectKeyRequest {
    /// Binds the exact projection target and trusted validator inputs to the
    /// authenticated tenant, site, and purpose.
    ///
    /// # Errors
    ///
    /// Rejects a cross-scope/unsupported target, a validator evaluated at a
    /// different world time, an over-budget validator collection, or a stable
    /// key encoding that cannot fit the exact persistence contract.
    pub fn new(
        context: ClaimStoreContext,
        target: StarterProjectionTarget,
        validator_results: Vec<BoundValidatorResult>,
    ) -> Result<Self, ProjectionError> {
        if validator_results.len() > MAX_BOUND_VALIDATOR_RESULTS
            || target.canonical_key_bytes().len() > MAX_STABLE_BELIEF_KEY_BYTES
        {
            return Err(ProjectionError::InputLimitExceeded);
        }
        let scope = target.scope();
        if Uuid::from_bytes(scope.tenant_id().into_bytes()) != context.tenant_id()
            || Uuid::from_bytes(scope.site_id().into_bytes()) != context.site_id()
            || scope.purpose().as_str() != context.purpose()
            || target.predicate().as_str() != target.profile().predicate()
            || validator_results
                .iter()
                .any(|bound| bound.evaluated_at() != target.evaluated_at())
        {
            return Err(ProjectionError::InvalidRequest);
        }
        Ok(Self {
            context,
            target,
            validator_results,
        })
    }

    /// Authenticated scope installed transaction-locally before all I/O.
    #[must_use]
    pub const fn context(&self) -> &ClaimStoreContext {
        &self.context
    }

    /// Exact subject, predicate, scope, profile, and world evaluation time.
    #[must_use]
    pub const fn target(&self) -> &StarterProjectionTarget {
        &self.target
    }

    /// Explicit typed results supplied by the trusted caller.
    #[must_use]
    pub fn validator_results(&self) -> &[BoundValidatorResult] {
        &self.validator_results
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        ClaimStoreContext,
        StarterProjectionTarget,
        Vec<BoundValidatorResult>,
    ) {
        (self.context, self.target, self.validator_results)
    }
}

impl Debug for ProjectKeyRequest {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProjectKeyRequest")
            .field("context", &"[REDACTED]")
            .field("target", &"[REDACTED]")
            .field("validator_result_count", &self.validator_results.len())
            .finish()
    }
}

/// Whether one projection transaction changed durable materialized state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectKeyStatus {
    /// The exact semantic output hash already existed; nothing was written.
    Unchanged,
    /// Current/history/lineage/outbox changed atomically once.
    Changed,
}

/// Redacted durable result of one explicit projection transaction.
pub struct ProjectKeyOutcome {
    status: ProjectKeyStatus,
    belief_id: Uuid,
    belief_history_id: Uuid,
    projection_revision: u64,
    projection_output_sha256: [u8; 32],
}

impl ProjectKeyOutcome {
    pub(crate) const fn new(
        status: ProjectKeyStatus,
        belief_id: Uuid,
        belief_history_id: Uuid,
        projection_revision: u64,
        projection_output_sha256: [u8; 32],
    ) -> Self {
        Self {
            status,
            belief_id,
            belief_history_id,
            projection_revision,
            projection_output_sha256,
        }
    }

    #[must_use]
    pub const fn status(&self) -> ProjectKeyStatus {
        self.status
    }

    #[must_use]
    pub const fn belief_id(&self) -> Uuid {
        self.belief_id
    }

    #[must_use]
    /// Existing latest immutable history ID on `Unchanged`, or the newly
    /// inserted immutable history ID on `Changed`.
    pub const fn belief_history_id(&self) -> Uuid {
        self.belief_history_id
    }

    #[must_use]
    pub const fn projection_revision(&self) -> u64 {
        self.projection_revision
    }

    #[must_use]
    pub const fn projection_output_sha256(&self) -> &[u8; 32] {
        &self.projection_output_sha256
    }
}

impl Debug for ProjectKeyOutcome {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProjectKeyOutcome")
            .field("status", &self.status)
            .field("belief_id", &"[REDACTED]")
            .field("belief_history_id", &"[REDACTED]")
            .field("projection_revision", &self.projection_revision)
            .field("projection_output_sha256", &"[REDACTED]")
            .finish()
    }
}

/// Stable value-free failures at the projection repository seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    InvalidRequest,
    InputLimitExceeded,
    NotFound,
    IneligibleValidatorInput,
    SourceQualificationRequired,
    AmbiguousHomewalkSource,
    Adjudication,
    Conflict,
    Database,
    InvalidStoredState,
}

impl Display for ProjectionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRequest => "projection request is invalid",
            Self::InputLimitExceeded => "projection input exceeds its bounded limit",
            Self::NotFound => "projection prerequisite was not found in the current scope",
            Self::IneligibleValidatorInput => "validator input is not bound to this projection",
            Self::SourceQualificationRequired => "projection requires source qualification",
            Self::AmbiguousHomewalkSource => "projection source origin is ambiguous",
            Self::Adjudication => "belief adjudication failed",
            Self::Conflict => "projection conflicts with durable state",
            Self::Database => "projection database operation failed",
            Self::InvalidStoredState => "projection durable state is invalid",
        })
    }
}

impl Error for ProjectionError {}

/// Storage seam for one deep, atomic projection operation.
pub trait ProjectionRepository {
    fn project_key(
        &mut self,
        request: ProjectKeyRequest,
    ) -> impl Future<Output = Result<ProjectKeyOutcome, ProjectionError>> + Send;
}
