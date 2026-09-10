//! Internal Draft multi-key world reads over verified canonical replay inputs.
//!
//! The caller must authorize every complete target scope before calling. RLS
//! and parent visibility are additional checks, not a consent/authorization
//! service. No read authorizes an action or proves an observation is fresh.

use std::collections::BTreeSet;
use std::fmt;

use engram_core::claim::ExactTimestamp;
use engram_hub::claims::{scope_claim_transaction, ClaimStoreContext};
use engram_state::belief::StarterBeliefSnapshot;
use engram_state::starter::{
    project_beliefs, StarterProjection, StarterProjectionRequest, StarterProjectionTarget,
};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};
use uuid::Uuid;

use super::{
    exact_timestamp, load_revision_input, row_bytes, row_digest, row_revision, row_uuid,
    snapshot_clock, RevisionHead, REVISION_COLUMNS,
};
use crate::{RebuildError, RebuildPoint, RebuildRequest};

const MAX_WORLD_KEYS: usize = 32;

/// Bounded exact keys in already authorized scopes. Each target's evaluation
/// time selects a world-valid segment; it does not re-evaluate validators.
pub struct WorldReadRequest {
    rebuild: RebuildRequest,
    targets: Vec<StarterProjectionTarget>,
}

impl WorldReadRequest {
    /// Validates and canonically orders complete keys without widening scopes.
    ///
    /// # Errors
    /// Rejects empty, duplicate, oversized, cross-context or mismatched keys.
    pub fn new(
        context: ClaimStoreContext,
        mut targets: Vec<StarterProjectionTarget>,
        point: RebuildPoint,
    ) -> Result<Self, RebuildError> {
        if targets.is_empty() || targets.len() > MAX_WORLD_KEYS {
            return Err(RebuildError::InputLimitExceeded);
        }
        let mut keys = BTreeSet::new();
        for target in &targets {
            let scope = target.scope();
            let key = target.canonical_key_bytes();
            if Uuid::from_bytes(scope.tenant_id().into_bytes()) != context.tenant_id()
                || Uuid::from_bytes(scope.site_id().into_bytes()) != context.site_id()
                || scope.purpose().as_str() != context.purpose()
                || target.predicate().as_str() != target.profile().predicate()
                || key.len() > crate::MAX_STABLE_BELIEF_KEY_BYTES
                || !keys.insert(key)
            {
                return Err(RebuildError::InvalidRequest);
            }
        }
        targets.sort_by_key(StarterProjectionTarget::canonical_key_bytes);
        Ok(Self {
            rebuild: RebuildRequest::new(context, point),
            targets,
        })
    }

    #[must_use]
    pub fn targets(&self) -> &[StarterProjectionTarget] {
        &self.targets
    }

    #[must_use]
    pub const fn point(&self) -> RebuildPoint {
        self.rebuild.point()
    }
}

/// Two strictly ordered exact record cuts over the same bounded complete keys.
/// The caller must authorize every target scope before requesting either cut.
pub struct WorldDiffRequest {
    before: WorldReadRequest,
    after: WorldReadRequest,
}

impl WorldDiffRequest {
    /// Applies the existing key limits and rejects equal or reversed cuts.
    ///
    /// # Errors
    /// Returns the same key-validation errors as `WorldReadRequest`, or
    /// `InvalidRequest` when the exact record cuts are not strictly ordered.
    pub fn new(
        context: ClaimStoreContext,
        targets: Vec<StarterProjectionTarget>,
        before_recorded_as_of: ExactTimestamp,
        recorded_as_of: ExactTimestamp,
    ) -> Result<Self, RebuildError> {
        if before_recorded_as_of >= recorded_as_of {
            return Err(RebuildError::InvalidRequest);
        }
        let before = WorldReadRequest::new(
            context.clone(),
            targets,
            RebuildPoint::RecordedThrough(before_recorded_as_of),
        )?;
        let after = WorldReadRequest::new(
            context,
            before.targets.clone(),
            RebuildPoint::RecordedThrough(recorded_as_of),
        )?;
        Ok(Self { before, after })
    }
}

/// Both verified record cuts from one read-only database snapshot.
/// Neither side is returned if either side fails canonical verification.
pub struct WorldDiffResult {
    before: WorldReadResult,
    after: WorldReadResult,
}

impl WorldDiffResult {
    #[must_use]
    pub const fn read_at(&self) -> ExactTimestamp {
        self.before.read_at()
    }

    #[must_use]
    pub const fn before(&self) -> &WorldReadResult {
        &self.before
    }

    #[must_use]
    pub const fn after(&self) -> &WorldReadResult {
        &self.after
    }
}

/// One read-only database snapshot, never a durable knowledge watermark.
pub struct WorldReadResult {
    read_at: ExactTimestamp,
    point: RebuildPoint,
    entries: Vec<WorldReadEntry>,
}

impl WorldReadResult {
    #[must_use]
    pub const fn read_at(&self) -> ExactTimestamp {
        self.read_at
    }
    #[must_use]
    pub const fn point(&self) -> RebuildPoint {
        self.point
    }
    #[must_use]
    pub fn entries(&self) -> &[WorldReadEntry] {
        &self.entries
    }
}

/// An explicit requested key, including keys with no visible projection.
pub struct WorldReadEntry {
    target: StarterProjectionTarget,
    revision: Option<VerifiedWorldRevision>,
}

impl WorldReadEntry {
    #[must_use]
    pub const fn target(&self) -> &StarterProjectionTarget {
        &self.target
    }
    #[must_use]
    pub const fn revision(&self) -> Option<&VerifiedWorldRevision> {
        self.revision.as_ref()
    }
    /// No segment is not a selected value and must never become a default fact.
    #[must_use]
    pub fn snapshot(&self) -> Option<&StarterBeliefSnapshot> {
        self.revision
            .as_ref()?
            .snapshot_at(self.target.evaluated_at())
    }
}

/// Exact regenerated output and its complete canonical Claims, edges and
/// bound validator inputs. No free-form JSON projection is trusted here.
pub struct VerifiedWorldRevision {
    belief_id: Uuid,
    history_id: Uuid,
    projection_revision: u64,
    recorded_at: ExactTimestamp,
    inputs: StarterProjectionRequest,
    projection: StarterProjection,
}

impl VerifiedWorldRevision {
    #[must_use]
    pub const fn belief_id(&self) -> Uuid {
        self.belief_id
    }
    #[must_use]
    pub const fn belief_history_id(&self) -> Uuid {
        self.history_id
    }
    #[must_use]
    pub const fn projection_revision(&self) -> u64 {
        self.projection_revision
    }
    #[must_use]
    pub const fn recorded_at(&self) -> ExactTimestamp {
        self.recorded_at
    }
    #[must_use]
    pub const fn inputs(&self) -> &StarterProjectionRequest {
        &self.inputs
    }
    #[must_use]
    pub const fn projection(&self) -> &StarterProjection {
        &self.projection
    }
    /// Selects the exact half-open segment, preserving UNKNOWN and DISPUTED.
    /// This neither refreshes the source nor overwrites its immutable time.
    #[must_use]
    pub fn snapshot_at(&self, world_at: ExactTimestamp) -> Option<&StarterBeliefSnapshot> {
        self.projection
            .history()
            .iter()
            .chain(std::iter::once(self.projection.current()))
            .find(|snapshot| {
                let interval = snapshot.valid_time();
                interval.start() <= world_at && interval.end().is_none_or(|end| world_at < end)
            })
    }
}

macro_rules! redacted_debug {
    ($($name:ident),+ $(,)?) => {$(
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "([REDACTED])"))
            }
        }
    )+};
}
redacted_debug!(
    WorldReadRequest,
    WorldReadResult,
    WorldDiffRequest,
    WorldDiffResult,
    WorldReadEntry,
    VerifiedWorldRevision
);

/// Reads all requested complete keys in one scoped, repeatable-read snapshot.
/// The current view additionally verifies the exact materialized pointer and
/// bytes. A hidden replay parent or corrupt receipt fails the whole read.
///
/// # Errors
/// Returns a redacted canonical replay error; never returns a partial set on
/// corruption, unavailable lineage or resource/database failure.
pub async fn read_world_memory(
    client: &mut Client,
    request: &WorldReadRequest,
) -> Result<WorldReadResult, RebuildError> {
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| RebuildError::Database)?;
    scope_claim_transaction(&transaction, request.rebuild.context())
        .await
        .map_err(|_| RebuildError::Database)?;
    super::require_legacy_visibility(&transaction).await?;
    let read_at = snapshot_clock(&transaction).await?;
    let result = read_in_transaction(&transaction, request, read_at).await?;
    transaction
        .commit()
        .await
        .map_err(|_| RebuildError::Database)?;
    Ok(result)
}

/// Reads both exact record cuts atomically, using one scope, snapshot and
/// read timestamp. Each cut retains its immutable replay inputs and world-time
/// segments. This is an internal reader, not a current-consent decision.
///
/// # Errors
/// Fails the entire diff if either cut has corrupt or unavailable lineage,
/// exceeds canonical replay limits, or encounters a database failure.
pub async fn read_world_memory_diff(
    client: &mut Client,
    request: &WorldDiffRequest,
) -> Result<WorldDiffResult, RebuildError> {
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(|_| RebuildError::Database)?;
    scope_claim_transaction(&transaction, request.before.rebuild.context())
        .await
        .map_err(|_| RebuildError::Database)?;
    super::require_legacy_visibility(&transaction).await?;
    let read_at = snapshot_clock(&transaction).await?;
    let before = read_in_transaction(&transaction, &request.before, read_at).await?;
    let after = read_in_transaction(&transaction, &request.after, read_at).await?;
    transaction
        .commit()
        .await
        .map_err(|_| RebuildError::Database)?;
    Ok(WorldDiffResult { before, after })
}

async fn read_in_transaction(
    transaction: &Transaction<'_>,
    request: &WorldReadRequest,
    read_at: ExactTimestamp,
) -> Result<WorldReadResult, RebuildError> {
    let mut entries = Vec::with_capacity(request.targets.len());
    for target in &request.targets {
        let revision = read_revision(transaction, &request.rebuild, target).await?;
        entries.push(WorldReadEntry {
            target: target.clone(),
            revision,
        });
    }
    Ok(WorldReadResult {
        read_at,
        point: request.point(),
        entries,
    })
}

async fn read_revision(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
    target: &StarterProjectionTarget,
) -> Result<Option<VerifiedWorldRevision>, RebuildError> {
    let (seconds, nanos) = match request.point() {
        RebuildPoint::Current => (None, None),
        RebuildPoint::RecordedThrough(time) => (
            Some(time.seconds()),
            Some(i32::try_from(time.nanos()).map_err(|_| RebuildError::InvalidRequest)?),
        ),
    };
    let key = target.canonical_key_bytes();
    let hash = target.key_hash().into_bytes().to_vec();
    let row = transaction.query_opt(&format!(
        "SELECT {REVISION_COLUMNS} FROM engram.belief_history
         WHERE tenant_id = engram.current_tenant_id() AND site_id = engram.current_site_id()
           AND purpose_scope = ARRAY[$1::text] AND belief_contract_version = 1
           AND stable_belief_key_bytes = $2 AND stable_belief_key_sha256 = $3
           AND ($4::bigint IS NULL OR (recorded_at_seconds, recorded_at_nanos) <= ($4::bigint, $5::integer))
         ORDER BY projection_revision DESC, belief_history_id DESC LIMIT 1"),
        &[&request.context().purpose(), &key, &hash, &seconds, &nanos])
        .await.map_err(|_| RebuildError::Database)?;
    let head = row.as_ref().map(RevisionHead::from_row).transpose()?;
    if request.point() == RebuildPoint::Current {
        check_current(transaction, request, &key, &hash, head.as_ref()).await?;
    }
    let (Some(row), Some(head)) = (row, head) else {
        return Ok(None);
    };
    let inputs = load_revision_input(transaction, request, &head).await?;
    let projection = project_beliefs(&inputs).map_err(|_| RebuildError::Projection)?;
    if projection.canonical_input_v1_bytes() != head.expected_input_bytes
        || projection.input_hash().into_bytes() != head.expected_input_sha256
        || projection.canonical_v1_bytes() != head.expected_output_bytes
        || projection.projection_hash().into_bytes() != head.expected_output_sha256
    {
        return Err(RebuildError::InvalidStoredState);
    }
    Ok(Some(VerifiedWorldRevision {
        belief_id: head.belief_id,
        history_id: head.history_id,
        projection_revision: head.revision,
        recorded_at: exact_timestamp(&row, 35, 36)?,
        inputs,
        projection,
    }))
}

async fn check_current(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
    key: &[u8],
    hash: &[u8],
    head: Option<&RevisionHead>,
) -> Result<(), RebuildError> {
    let row = transaction
        .query_opt(
            "SELECT belief_id, latest_belief_history_id, projection_revision,
                stable_belief_key_bytes, stable_belief_key_sha256,
                canonical_v1_bytes, projection_output_sha256
         FROM engram.beliefs_current
         WHERE tenant_id = engram.current_tenant_id() AND site_id = engram.current_site_id()
           AND purpose_scope = ARRAY[$1::text] AND belief_contract_version = 1
           AND stable_belief_key_bytes = $2 AND stable_belief_key_sha256 = $3",
            &[&request.context().purpose(), &key, &hash],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    match (row, head) {
        (None, None) => Ok(()),
        (Some(row), Some(head)) if current_matches(&row, head)? => Ok(()),
        _ => Err(RebuildError::InvalidStoredState),
    }
}

fn current_matches(row: &Row, head: &RevisionHead) -> Result<bool, RebuildError> {
    Ok(row_uuid(row, 0)? == head.belief_id
        && row_uuid(row, 1)? == head.history_id
        && row_revision(row, 2)? == head.revision
        && row_bytes(row, 3)? == head.stable_key_bytes
        && row_digest(row, 4)? == head.stable_key_sha256
        && row_bytes(row, 5)? == head.expected_output_bytes
        && row_digest(row, 6)? == head.expected_output_sha256)
}
