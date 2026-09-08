//! Human identity-hypothesis resolution and exact merge compensation.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use chrono::{DateTime, Utc};
pub use engram_core::entity::HumanIdentityOutcome;
use engram_core::entity::{
    ActorId, ClaimId, EntityId, EntityMerge, EntitySplit, EntityStatus, EventId, EvidenceSegmentId,
    HypothesisId, IdentityHypothesis, IdentityResolution, MergeDecisionBasis, MergeId, MergeSource,
    ResolutionId, SiteId, SplitId,
};
use tokio_postgres::{Client, IsolationLevel, NoTls, Row, Transaction};
use uuid::Uuid;

use crate::entities::postgres::{
    affected_claims_for_source, core_actor_id, core_claim_id, core_entity_id, core_event_id,
    core_evidence_segment_id, entity_uuid, event_uuid, hypothesis_uuid, insert_merge_lineage,
    insert_split_lineage, load_hypothesis, load_merge, local_database_config,
    lock_entity_projections, map_db_error, merge_uuid, scope_transaction,
};
use crate::entities::{EntityRegistryContext, EntityRegistryError};

/// Concrete scoped `PostgreSQL` workflow for human identity review.
pub struct IdentityWorkflow {
    client: Client,
    context: EntityRegistryContext,
}

/// Current durable state of one immutable identity hypothesis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IdentityCaseState {
    Open,
    AutomaticallyMerged {
        merge_id: MergeId,
        target_entity_id: EntityId,
        selected_probability: f64,
        reversed_by: Option<SplitId>,
    },
    RemainUnresolved {
        resolution_id: ResolutionId,
        resolution_event_id: EventId,
    },
    ConfirmedNew {
        resolution_id: ResolutionId,
        resolution_event_id: EventId,
        selected_probability: f64,
    },
    Merged {
        resolution_id: ResolutionId,
        resolution_event_id: EventId,
        merge_id: MergeId,
        target_entity_id: EntityId,
        selected_probability: f64,
        reversed_by: Option<SplitId>,
    },
}

/// Immutable hypothesis plus its append-only review state.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityCase {
    hypothesis: IdentityHypothesis,
    hypothesis_recorded_at: DateTime<Utc>,
    state: IdentityCaseState,
    resolution: Option<IdentityResolutionAudit>,
    merge: Option<IdentityMergeAudit>,
    split: Option<IdentitySplitAudit>,
}

impl IdentityCase {
    #[must_use]
    pub const fn hypothesis(&self) -> &IdentityHypothesis {
        &self.hypothesis
    }

    #[must_use]
    pub const fn state(&self) -> IdentityCaseState {
        self.state
    }

    #[must_use]
    pub const fn hypothesis_recorded_at(&self) -> &DateTime<Utc> {
        &self.hypothesis_recorded_at
    }

    #[must_use]
    pub const fn resolution(&self) -> Option<&IdentityResolutionAudit> {
        self.resolution.as_ref()
    }

    #[must_use]
    pub const fn merge(&self) -> Option<&IdentityMergeAudit> {
        self.merge.as_ref()
    }

    #[must_use]
    pub const fn split(&self) -> Option<&IdentitySplitAudit> {
        self.split.as_ref()
    }
}

/// Bounded immutable resolution audit record exposed to trusted adapters.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityResolutionAudit {
    pub resolution_id: ResolutionId,
    pub resolution_event_id: EventId,
    pub actor_id: ActorId,
    pub outcome: HumanIdentityOutcome,
    pub selected_entity_id: Option<EntityId>,
    pub selected_probability: Option<f64>,
    pub reason: String,
    pub recorded_at: DateTime<Utc>,
}

/// Bounded immutable merge lineage exposed to trusted adapters.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityMergeAudit {
    pub merge_id: MergeId,
    pub decision_basis: MergeDecisionBasis,
    pub resolution_id: Option<ResolutionId>,
    pub sources: Vec<MergeSource>,
    pub target_entity_id: EntityId,
    pub source_event_id: EventId,
    pub actor_id: ActorId,
    pub selected_probability: f64,
    pub evidence_segment_ids: Vec<EvidenceSegmentId>,
    pub affected_claim_ids: Vec<ClaimId>,
    pub recorded_at: DateTime<Utc>,
}

/// Bounded immutable compensating split lineage exposed to trusted adapters.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentitySplitAudit {
    pub split_id: SplitId,
    pub compensates_merge_id: MergeId,
    pub source_entity_id: EntityId,
    pub target_entity_ids: Vec<EntityId>,
    pub source_event_id: EventId,
    pub actor_id: ActorId,
    pub confidence: f64,
    pub evidence_segment_ids: Vec<EvidenceSegmentId>,
    pub affected_claim_ids: Vec<ClaimId>,
    pub recorded_at: DateTime<Utc>,
}

/// One human outcome request. Actor, scope, IDs, and lineage are server-derived.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdentityResolutionCommand {
    resolution_id: ResolutionId,
    hypothesis_id: HypothesisId,
    resolution_event_id: EventId,
    outcome: HumanIdentityOutcome,
    reason: String,
}

impl IdentityResolutionCommand {
    /// Builds a command with an immutable bounded human audit reason.
    ///
    /// # Errors
    ///
    /// Rejects an empty, untrimmed, NUL-bearing, or over-budget reason.
    pub fn new(
        resolution_id: ResolutionId,
        hypothesis_id: HypothesisId,
        resolution_event_id: EventId,
        outcome: HumanIdentityOutcome,
        reason: impl Into<String>,
    ) -> Result<Self, IdentityWorkflowError> {
        let reason = reason.into();
        if reason.is_empty()
            || reason.len() > 256
            || reason.trim() != reason
            || reason.contains('\0')
        {
            return Err(IdentityWorkflowError::InvalidRequest);
        }
        Ok(Self {
            resolution_id,
            hypothesis_id,
            resolution_event_id,
            outcome,
            reason,
        })
    }
}

/// One request to append exact compensation for a human merge.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(clippy::struct_field_names)]
pub struct IdentityReverseMergeCommand {
    split_id: SplitId,
    merge_id: MergeId,
    compensation_event_id: EventId,
}

impl IdentityReverseMergeCommand {
    #[must_use]
    pub const fn new(split_id: SplitId, merge_id: MergeId, compensation_event_id: EventId) -> Self {
        Self {
            split_id,
            merge_id,
            compensation_event_id,
        }
    }
}

/// Whether a write appended history or exactly replayed an earlier command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityAppendDisposition {
    Applied,
    Duplicate,
}

/// Durable state returned after a resolution or compensation attempt.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentityReceipt {
    disposition: IdentityAppendDisposition,
    case: IdentityCase,
}

impl IdentityReceipt {
    #[must_use]
    pub const fn disposition(&self) -> IdentityAppendDisposition {
        self.disposition
    }

    #[must_use]
    pub const fn case(&self) -> &IdentityCase {
        &self.case
    }
}

/// Stable failures at the identity workflow boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdentityWorkflowError {
    InvalidContext,
    LocalDatabaseRequired,
    InvalidRequest,
    NotFound,
    Conflict,
    IdempotencyConflict,
    AlreadyCompensated,
    Database,
    InvalidStoredState,
}

impl Display for IdentityWorkflowError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "identity workflow context is invalid",
            Self::LocalDatabaseRequired => "identity workflow requires a local database",
            Self::InvalidRequest => "identity workflow request is invalid",
            Self::NotFound => "identity workflow record was not found",
            Self::Conflict => "identity hypothesis conflicts with current state",
            Self::IdempotencyConflict => "identity Event was already used by another command",
            Self::AlreadyCompensated => "identity merge already has compensating history",
            Self::Database => "identity workflow database operation failed",
            Self::InvalidStoredState => "identity workflow stored state is invalid",
        })
    }
}

impl Error for IdentityWorkflowError {}

impl From<EntityRegistryError> for IdentityWorkflowError {
    fn from(value: EntityRegistryError) -> Self {
        match value {
            EntityRegistryError::InvalidContext => Self::InvalidContext,
            EntityRegistryError::LocalDatabaseRequired => Self::LocalDatabaseRequired,
            EntityRegistryError::InvalidRequest => Self::InvalidRequest,
            EntityRegistryError::NotFound => Self::NotFound,
            EntityRegistryError::Conflict => Self::Conflict,
            EntityRegistryError::AlreadyCompensated => Self::AlreadyCompensated,
            EntityRegistryError::Database => Self::Database,
            EntityRegistryError::InvalidStoredState => Self::InvalidStoredState,
        }
    }
}

impl IdentityWorkflow {
    /// Opens the explicit no-TLS loopback/Unix-socket candidate.
    ///
    /// # Errors
    ///
    /// Rejects non-local endpoints and connection failures.
    pub async fn open_local_candidate(
        database_url: &str,
        context: EntityRegistryContext,
    ) -> Result<Self, IdentityWorkflowError> {
        let config = local_database_config(database_url).map_err(IdentityWorkflowError::from)?;
        let (client, connection) = config
            .connect(NoTls)
            .await
            .map_err(|_| IdentityWorkflowError::Database)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self { client, context })
    }

    /// Loads one immutable hypothesis and all currently appended review history.
    ///
    /// # Errors
    ///
    /// Returns stable scope, storage, or invalid-state failures.
    pub async fn get_case(
        &mut self,
        hypothesis_id: HypothesisId,
    ) -> Result<IdentityCase, IdentityWorkflowError> {
        let transaction = self
            .client
            .transaction()
            .await
            .map_err(map_workflow_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(IdentityWorkflowError::from)?;
        let case = load_case(&transaction, hypothesis_id).await?;
        transaction.commit().await.map_err(map_workflow_db_error)?;
        Ok(case)
    }

    /// Appends exactly one human outcome without mutating its source hypothesis.
    ///
    /// # Errors
    ///
    /// Rejects hidden or unadmitted lineage, stale projections, inexact
    /// candidates, and conflicting replays.
    pub async fn resolve(
        &mut self,
        command: IdentityResolutionCommand,
    ) -> Result<IdentityReceipt, IdentityWorkflowError> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_workflow_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(IdentityWorkflowError::from)?;
        let receipt = resolve_in_transaction(&transaction, &self.context, command).await?;
        transaction.commit().await.map_err(map_workflow_db_error)?;
        Ok(receipt)
    }

    /// Appends one exact split and restores the recorded source projection.
    ///
    /// # Errors
    ///
    /// Rejects automatic, hidden, stale, already-compensated, or inexact
    /// merge history and conflicting replays.
    pub async fn reverse_merge(
        &mut self,
        command: IdentityReverseMergeCommand,
    ) -> Result<IdentityReceipt, IdentityWorkflowError> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_workflow_db_error)?;
        scope_transaction(&transaction, &self.context)
            .await
            .map_err(IdentityWorkflowError::from)?;
        let receipt = reverse_merge_in_transaction(&transaction, &self.context, command).await?;
        transaction.commit().await.map_err(map_workflow_db_error)?;
        Ok(receipt)
    }
}

/// Resolves the complete canonical identity case inside a caller-owned transaction.
///
/// The caller must use READ COMMITTED and install this authenticated context
/// with `scope_transaction`. Existing sorted locks, retry classification,
/// source checks and exact lineage guards remain owned here. On error the
/// caller must roll back the whole transaction; success becomes durable only
/// when the caller commits. This does not qualify a Homewalk source or review.
#[allow(clippy::too_many_lines)]
pub(crate) async fn resolve_in_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
    command: IdentityResolutionCommand,
) -> Result<IdentityReceipt, IdentityWorkflowError> {
    lock_workflow_ids(
        transaction,
        [
            hypothesis_uuid(command.hypothesis_id),
            Uuid::from_bytes(command.resolution_id.into_bytes()),
            event_uuid(command.resolution_event_id),
        ],
    )
    .await?;
    let actor_id = core_actor_id(context.actor_id()).map_err(IdentityWorkflowError::from)?;

    if let Some(existing) =
        resolution_row_for_hypothesis(transaction, command.hypothesis_id).await?
    {
        if resolution_row_matches(&existing, &command, actor_id)? {
            let case = load_case(transaction, command.hypothesis_id).await?;
            return Ok(IdentityReceipt {
                disposition: IdentityAppendDisposition::Duplicate,
                case,
            });
        }
        return Err(IdentityWorkflowError::Conflict);
    }
    if resolution_id_is_used(transaction, command.resolution_id).await? {
        return Err(IdentityWorkflowError::IdempotencyConflict);
    }
    if resolution_event_is_used(transaction, command.resolution_event_id).await? {
        return Err(IdentityWorkflowError::IdempotencyConflict);
    }

    let stored = load_hypothesis(transaction, command.hypothesis_id)
        .await
        .map_err(IdentityWorkflowError::from)?;
    let hypothesis = &stored.hypothesis;
    let site_id = core_site(context.site_id())?;
    require_human_event(transaction, command.resolution_event_id, actor_id).await?;
    let resolution_id = command.resolution_id;
    let resolution = IdentityResolution::new(
        resolution_id,
        command.resolution_event_id,
        actor_id,
        hypothesis,
        command.outcome,
    )
    .map_err(|_| IdentityWorkflowError::InvalidRequest)?;

    let selected_probability = resolution.selected_probability();
    let purpose_scope = vec![context.purpose().to_owned()];
    match command.outcome {
        HumanIdentityOutcome::RemainUnresolved => {
            insert_resolution(
                transaction,
                &resolution,
                None,
                None,
                &command.reason,
                &purpose_scope,
            )
            .await?;
        }
        HumanIdentityOutcome::ConfirmNewEntity => {
            let observed = hypothesis.observed_entity_id();
            require_unresolved_projection(transaction, observed, None, context.purpose()).await?;
            insert_resolution(
                transaction,
                &resolution,
                None,
                None,
                &command.reason,
                &purpose_scope,
            )
            .await?;
            let updated = transaction
                .execute(
                    "UPDATE engram.entities
                     SET status = 'ACTIVE'
                     WHERE tenant_id = engram.current_tenant_id()
                       AND site_id = engram.current_site_id()
                       AND entity_id = $1
                       AND status = 'UNRESOLVED'
                       AND merge_target_entity_id IS NULL
                       AND current_merge_id IS NULL",
                    &[&entity_uuid(observed)],
                )
                .await
                .map_err(map_workflow_db_error)?;
            if updated != 1 {
                return Err(IdentityWorkflowError::Conflict);
            }
        }
        HumanIdentityOutcome::MergeExistingEntity(target_entity_id) => {
            let observed = hypothesis.observed_entity_id();
            let mut projections =
                lock_entity_projections(transaction, [observed, target_entity_id])
                    .await
                    .map_err(IdentityWorkflowError::from)?;
            let (source_status, source_purposes, source_target, source_current_merge) = projections
                .remove(&observed)
                .ok_or(IdentityWorkflowError::NotFound)?;
            let (target_status, _, target_target, target_current_merge) = projections
                .remove(&target_entity_id)
                .ok_or(IdentityWorkflowError::NotFound)?;
            if source_status != EntityStatus::Unresolved
                || source_target.is_some()
                || source_current_merge.is_some()
                || source_purposes.as_slice() != [context.purpose()]
                || target_status != EntityStatus::Active
                || target_target.is_some()
                || target_current_merge.is_some()
            {
                return Err(IdentityWorkflowError::Conflict);
            }
            let affected_claims = affected_claims_for_source(transaction, observed)
                .await
                .map_err(IdentityWorkflowError::from)?
                .into_iter()
                .collect::<Vec<_>>();
            let evidence = hypothesis
                .evidence_segment_ids()
                .copied()
                .collect::<Vec<_>>();
            let merge_id = new_merge_id(transaction).await?;
            let merge = EntityMerge::human(
                merge_id,
                &resolution,
                hypothesis,
                site_id,
                vec![MergeSource::new(observed, EntityStatus::Unresolved)
                    .map_err(|_| IdentityWorkflowError::InvalidStoredState)?],
                evidence,
                affected_claims,
            )
            .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
            insert_resolution(
                transaction,
                &resolution,
                Some(target_entity_id),
                Some(merge_id),
                &command.reason,
                &purpose_scope,
            )
            .await?;
            insert_human_merge(transaction, &merge, resolution_id, &purpose_scope).await?;
            let updated = transaction
                .execute(
                    "UPDATE engram.entities
                     SET status = 'MERGED', current_merge_id = $1,
                         merge_target_entity_id = $2
                     WHERE tenant_id = engram.current_tenant_id()
                       AND site_id = engram.current_site_id()
                       AND entity_id = $3
                       AND status = 'UNRESOLVED'
                       AND merge_target_entity_id IS NULL
                       AND current_merge_id IS NULL",
                    &[
                        &merge_uuid(merge_id),
                        &entity_uuid(target_entity_id),
                        &entity_uuid(observed),
                    ],
                )
                .await
                .map_err(map_workflow_db_error)?;
            if updated != 1 {
                return Err(IdentityWorkflowError::Conflict);
            }
        }
    }
    debug_assert_eq!(selected_probability, resolution.selected_probability());
    let case = load_case(transaction, command.hypothesis_id).await?;
    Ok(IdentityReceipt {
        disposition: IdentityAppendDisposition::Applied,
        case,
    })
}

/// Compensates the complete canonical human merge inside a caller-owned transaction.
///
/// The caller must use READ COMMITTED and install this authenticated context
/// with `scope_transaction`. Existing sorted locks, retry classification,
/// source checks and exact lineage guards remain owned here. On error the
/// caller must roll back the whole transaction; success becomes durable only
/// when the caller commits. This does not qualify a Homewalk source or review.
#[allow(clippy::too_many_lines)]
pub(crate) async fn reverse_merge_in_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
    command: IdentityReverseMergeCommand,
) -> Result<IdentityReceipt, IdentityWorkflowError> {
    lock_workflow_ids(
        transaction,
        [
            merge_uuid(command.merge_id),
            Uuid::from_bytes(command.split_id.into_bytes()),
            event_uuid(command.compensation_event_id),
        ],
    )
    .await?;

    let merge = load_merge(transaction, command.merge_id)
        .await
        .map_err(IdentityWorkflowError::from)?;
    if merge.decision_basis() != MergeDecisionBasis::Human || merge.resolution_id().is_none() {
        return Err(IdentityWorkflowError::InvalidRequest);
    }
    let actor_id = core_actor_id(context.actor_id()).map_err(IdentityWorkflowError::from)?;
    let evidence =
        require_human_event(transaction, command.compensation_event_id, actor_id).await?;
    if evidence.is_empty() {
        return Err(IdentityWorkflowError::InvalidRequest);
    }

    if let Some(row) = split_for_merge(transaction, command.merge_id).await? {
        let split_id = core_split(row_uuid(&row, 0)?)?;
        let event_id = core_event_id(row_uuid(&row, 1)?).map_err(IdentityWorkflowError::from)?;
        let split = load_split_audit(transaction, command.merge_id)
            .await?
            .ok_or(IdentityWorkflowError::InvalidStoredState)?;
        if split_id == command.split_id
            && event_id == command.compensation_event_id
            && split.actor_id == actor_id
        {
            let case = load_case(transaction, merge.source_hypothesis_id()).await?;
            return Ok(IdentityReceipt {
                disposition: IdentityAppendDisposition::Duplicate,
                case,
            });
        }
        return Err(IdentityWorkflowError::AlreadyCompensated);
    }
    if split_id_is_used(transaction, command.split_id).await? {
        return Err(IdentityWorkflowError::IdempotencyConflict);
    }
    if split_event_is_used(transaction, command.compensation_event_id).await? {
        return Err(IdentityWorkflowError::IdempotencyConflict);
    }

    let sources = merge.sources().copied().collect::<Vec<_>>();
    let mut projections = lock_entity_projections(
        transaction,
        std::iter::once(merge.target_entity_id()).chain(sources.iter().map(MergeSource::entity_id)),
    )
    .await
    .map_err(IdentityWorkflowError::from)?;
    let (target_status, target_purposes, target_target, target_current_merge) = projections
        .remove(&merge.target_entity_id())
        .ok_or(IdentityWorkflowError::NotFound)?;
    if target_status != EntityStatus::Active
        || target_target.is_some()
        || target_current_merge.is_some()
        || target_purposes.as_slice() != [context.purpose()]
    {
        return Err(IdentityWorkflowError::Conflict);
    }
    let stored_claims = merge.affected_claim_ids().copied().collect::<BTreeSet<_>>();
    for source in &sources {
        let (status, purposes, target, current_merge) = projections
            .remove(&source.entity_id())
            .ok_or(IdentityWorkflowError::NotFound)?;
        if status != EntityStatus::Merged
            || target != Some(merge.target_entity_id())
            || current_merge != Some(merge.merge_id())
            || purposes.as_slice() != [context.purpose()]
            || affected_claims_for_source(transaction, source.entity_id())
                .await
                .map_err(IdentityWorkflowError::from)?
                != stored_claims
        {
            return Err(IdentityWorkflowError::Conflict);
        }
    }
    let split_id = command.split_id;
    let split = EntitySplit::compensate(
        split_id,
        command.compensation_event_id,
        merge.site_id(),
        &merge,
        merge.target_entity_id(),
        sources.iter().map(MergeSource::entity_id).collect(),
        evidence,
        actor_id,
        merge.confidence(),
        stored_claims.into_iter().collect(),
    )
    .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    let purpose_scope = vec![context.purpose().to_owned()];
    insert_split(transaction, &split, &purpose_scope).await?;
    for source in &sources {
        let updated = transaction
            .execute(
                "UPDATE engram.entities
                 SET status = $1::text::engram.entity_status,
                     merge_target_entity_id = NULL,
                     current_merge_id = NULL
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND entity_id = $2
                   AND status = 'MERGED'
                   AND merge_target_entity_id = $3
                   AND current_merge_id = $4",
                &[
                    &source.prior_status().as_str(),
                    &entity_uuid(source.entity_id()),
                    &entity_uuid(merge.target_entity_id()),
                    &merge_uuid(merge.merge_id()),
                ],
            )
            .await
            .map_err(map_workflow_db_error)?;
        if updated != 1 {
            return Err(IdentityWorkflowError::Conflict);
        }
    }
    let case = load_case(transaction, merge.source_hypothesis_id()).await?;
    Ok(IdentityReceipt {
        disposition: IdentityAppendDisposition::Applied,
        case,
    })
}

pub(crate) async fn load_case(
    transaction: &Transaction<'_>,
    hypothesis_id: HypothesisId,
) -> Result<IdentityCase, IdentityWorkflowError> {
    let hypothesis = load_hypothesis(transaction, hypothesis_id)
        .await
        .map_err(IdentityWorkflowError::from)?
        .hypothesis;
    let hypothesis_recorded_at = transaction
        .query_one(
            "SELECT recorded_at FROM engram.identity_hypotheses
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND hypothesis_id = $1",
            &[&hypothesis_uuid(hypothesis_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
        .try_get::<_, DateTime<Utc>>(0)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let stored_merge_id = merge_id_for_hypothesis(transaction, hypothesis_id).await?;
    let (state, resolution, merge, split) =
        match resolution_row_for_hypothesis(transaction, hypothesis_id).await? {
            None => match stored_merge_id {
                None => {
                    require_open_projection(transaction, hypothesis.observed_entity_id()).await?;
                    (IdentityCaseState::Open, None, None, None)
                }
                Some(merge_id) => {
                    let merge = load_merge_audit(transaction, merge_id).await?;
                    if merge.decision_basis != MergeDecisionBasis::Automatic
                        || merge.resolution_id.is_some()
                    {
                        return Err(IdentityWorkflowError::InvalidStoredState);
                    }
                    let split = load_split_audit(transaction, merge_id).await?;
                    let state = IdentityCaseState::AutomaticallyMerged {
                        merge_id,
                        target_entity_id: merge.target_entity_id,
                        selected_probability: merge.selected_probability,
                        reversed_by: split.as_ref().map(|audit| audit.split_id),
                    };
                    (state, None, Some(merge), split)
                }
            },
            Some(row) => {
                let state = state_from_resolution_row(transaction, &row).await?;
                let resolution = resolution_audit_from_row(&row)?;
                let (merge, split) =
                    if let HumanIdentityOutcome::MergeExistingEntity(_) = resolution.outcome {
                        let merge_id = row
                            .try_get::<_, Option<Uuid>>(5)
                            .map_err(|_| IdentityWorkflowError::InvalidStoredState)?
                            .ok_or(IdentityWorkflowError::InvalidStoredState)
                            .and_then(core_merge)?;
                        if stored_merge_id != Some(merge_id) {
                            return Err(IdentityWorkflowError::InvalidStoredState);
                        }
                        let merge = load_merge_audit(transaction, merge_id).await?;
                        if merge.decision_basis != MergeDecisionBasis::Human
                            || merge.resolution_id != Some(resolution.resolution_id)
                        {
                            return Err(IdentityWorkflowError::InvalidStoredState);
                        }
                        let split = load_split_audit(transaction, merge_id).await?;
                        (Some(merge), split)
                    } else {
                        if stored_merge_id.is_some() {
                            return Err(IdentityWorkflowError::InvalidStoredState);
                        }
                        (None, None)
                    };
                (state, Some(resolution), merge, split)
            }
        };
    Ok(IdentityCase {
        hypothesis,
        hypothesis_recorded_at,
        state,
        resolution,
        merge,
        split,
    })
}

async fn merge_id_for_hypothesis(
    transaction: &Transaction<'_>,
    hypothesis_id: HypothesisId,
) -> Result<Option<MergeId>, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT merge_id FROM engram.entity_merges
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND source_hypothesis_id = $1",
            &[&hypothesis_uuid(hypothesis_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
        .map(|row| row_uuid(&row, 0).and_then(core_merge))
        .transpose()
}

async fn require_open_projection(
    transaction: &Transaction<'_>,
    observed_entity_id: EntityId,
) -> Result<(), IdentityWorkflowError> {
    let row = transaction
        .query_opt(
            "SELECT status::text, merge_target_entity_id
             FROM engram.entities
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND entity_id = $1",
            &[&entity_uuid(observed_entity_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
        .ok_or(IdentityWorkflowError::NotFound)?;
    let status = row
        .try_get::<_, String>(0)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let merge_target = row
        .try_get::<_, Option<Uuid>>(1)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    if status == "UNRESOLVED" && merge_target.is_none() {
        Ok(())
    } else {
        Err(IdentityWorkflowError::InvalidStoredState)
    }
}

fn resolution_audit_from_row(row: &Row) -> Result<IdentityResolutionAudit, IdentityWorkflowError> {
    let outcome_name = row
        .try_get::<_, String>(2)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let selected_entity_id = row
        .try_get::<_, Option<Uuid>>(3)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?
        .map(core_entity_id)
        .transpose()
        .map_err(IdentityWorkflowError::from)?;
    let outcome = match (outcome_name.as_str(), selected_entity_id) {
        ("REMAIN_UNRESOLVED", None) => HumanIdentityOutcome::RemainUnresolved,
        ("CONFIRM_NEW_ENTITY", None) => HumanIdentityOutcome::ConfirmNewEntity,
        ("MERGE_EXISTING_ENTITY", Some(entity_id)) => {
            HumanIdentityOutcome::MergeExistingEntity(entity_id)
        }
        _ => return Err(IdentityWorkflowError::InvalidStoredState),
    };
    let reason = row
        .try_get::<_, String>(6)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    if reason.is_empty() || reason.len() > 256 || reason.trim() != reason || reason.contains('\0') {
        return Err(IdentityWorkflowError::InvalidStoredState);
    }
    Ok(IdentityResolutionAudit {
        resolution_id: core_resolution(row_uuid(row, 0)?)?,
        resolution_event_id: core_event_id(row_uuid(row, 1)?)
            .map_err(IdentityWorkflowError::from)?,
        actor_id: core_actor_id(row_uuid(row, 7)?).map_err(IdentityWorkflowError::from)?,
        outcome,
        selected_entity_id,
        selected_probability: row
            .try_get(4)
            .map_err(|_| IdentityWorkflowError::InvalidStoredState)?,
        reason,
        recorded_at: row
            .try_get(8)
            .map_err(|_| IdentityWorkflowError::InvalidStoredState)?,
    })
}

async fn load_merge_audit(
    transaction: &Transaction<'_>,
    merge_id: MergeId,
) -> Result<IdentityMergeAudit, IdentityWorkflowError> {
    let merge = load_merge(transaction, merge_id)
        .await
        .map_err(IdentityWorkflowError::from)?;
    let recorded_at = transaction
        .query_one(
            "SELECT recorded_at FROM engram.entity_merges
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND merge_id = $1",
            &[&merge_uuid(merge_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
        .try_get::<_, DateTime<Utc>>(0)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    Ok(IdentityMergeAudit {
        merge_id,
        decision_basis: merge.decision_basis(),
        resolution_id: merge.resolution_id(),
        sources: merge.sources().copied().collect(),
        target_entity_id: merge.target_entity_id(),
        source_event_id: merge.source_event_id(),
        actor_id: merge.actor_id(),
        selected_probability: merge.confidence(),
        evidence_segment_ids: merge.evidence_segment_ids().copied().collect(),
        affected_claim_ids: merge.affected_claim_ids().copied().collect(),
        recorded_at,
    })
}

async fn load_split_audit(
    transaction: &Transaction<'_>,
    merge_id: MergeId,
) -> Result<Option<IdentitySplitAudit>, IdentityWorkflowError> {
    let Some(header) = transaction
        .query_opt(
            "SELECT split_id, source_entity_id, source_event_id, actor_id,
                    confidence, recorded_at, expected_target_count,
                    expected_evidence_segment_count, expected_affected_claim_count
             FROM engram.entity_splits
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND compensates_merge_id = $1",
            &[&merge_uuid(merge_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
    else {
        return Ok(None);
    };
    let split_id = core_split(row_uuid(&header, 0)?)?;
    let split_uuid = Uuid::from_bytes(split_id.into_bytes());
    let target_entity_ids = load_identity_members(
        transaction,
        "entity_split_targets",
        "target_entity_id",
        split_uuid,
    )
    .await?
    .into_iter()
    .map(core_entity_id)
    .collect::<Result<Vec<_>, _>>()
    .map_err(IdentityWorkflowError::from)?;
    let evidence_segment_ids = load_identity_members(
        transaction,
        "entity_split_evidence_segments",
        "evidence_segment_id",
        split_uuid,
    )
    .await?
    .into_iter()
    .map(core_evidence_segment_id)
    .collect::<Result<Vec<_>, _>>()
    .map_err(IdentityWorkflowError::from)?;
    let affected_claim_ids = load_identity_members(
        transaction,
        "entity_split_affected_claims",
        "claim_id",
        split_uuid,
    )
    .await?
    .into_iter()
    .map(core_claim_id)
    .collect::<Result<Vec<_>, _>>()
    .map_err(IdentityWorkflowError::from)?;
    let expected_target_count = bounded_stored_count(&header, 6)?;
    let expected_evidence_count = bounded_stored_count(&header, 7)?;
    let expected_claim_count = bounded_stored_count(&header, 8)?;
    if target_entity_ids.len() != expected_target_count
        || evidence_segment_ids.len() != expected_evidence_count
        || affected_claim_ids.len() != expected_claim_count
    {
        return Err(IdentityWorkflowError::InvalidStoredState);
    }
    Ok(Some(IdentitySplitAudit {
        split_id,
        compensates_merge_id: merge_id,
        source_entity_id: core_entity_id(row_uuid(&header, 1)?)
            .map_err(IdentityWorkflowError::from)?,
        target_entity_ids,
        source_event_id: core_event_id(row_uuid(&header, 2)?)
            .map_err(IdentityWorkflowError::from)?,
        actor_id: core_actor_id(row_uuid(&header, 3)?).map_err(IdentityWorkflowError::from)?,
        confidence: header
            .try_get(4)
            .map_err(|_| IdentityWorkflowError::InvalidStoredState)?,
        evidence_segment_ids,
        affected_claim_ids,
        recorded_at: header
            .try_get(5)
            .map_err(|_| IdentityWorkflowError::InvalidStoredState)?,
    }))
}

fn bounded_stored_count(row: &Row, index: usize) -> Result<usize, IdentityWorkflowError> {
    let count = row
        .try_get::<_, i32>(index)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let count = usize::try_from(count).map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    if (1..=256).contains(&count) {
        Ok(count)
    } else {
        Err(IdentityWorkflowError::InvalidStoredState)
    }
}

async fn load_identity_members(
    transaction: &Transaction<'_>,
    table: &str,
    value_column: &str,
    parent_id: Uuid,
) -> Result<Vec<Uuid>, IdentityWorkflowError> {
    let allowed = matches!(
        (table, value_column),
        ("entity_split_targets", "target_entity_id")
            | ("entity_split_evidence_segments", "evidence_segment_id")
            | ("entity_split_affected_claims", "claim_id")
    );
    if !allowed {
        return Err(IdentityWorkflowError::InvalidRequest);
    }
    let sql = format!(
        "SELECT {value_column} FROM engram.{table}
         WHERE tenant_id = engram.current_tenant_id()
           AND site_id = engram.current_site_id()
           AND split_id = $1
         ORDER BY {value_column}"
    );
    transaction
        .query(&sql, &[&parent_id])
        .await
        .map_err(map_workflow_db_error)?
        .iter()
        .map(|row| row_uuid(row, 0))
        .collect()
}

async fn state_from_resolution_row(
    transaction: &Transaction<'_>,
    row: &Row,
) -> Result<IdentityCaseState, IdentityWorkflowError> {
    let resolution_id = core_resolution(row_uuid(row, 0)?)?;
    let event_id = core_event_id(row_uuid(row, 1)?).map_err(IdentityWorkflowError::from)?;
    let outcome = row
        .try_get::<_, String>(2)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let selected = row
        .try_get::<_, Option<Uuid>>(3)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let probability = row
        .try_get::<_, Option<f64>>(4)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let merge_id = row
        .try_get::<_, Option<Uuid>>(5)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    match (outcome.as_str(), selected, probability, merge_id) {
        ("REMAIN_UNRESOLVED", None, None, None) => Ok(IdentityCaseState::RemainUnresolved {
            resolution_id,
            resolution_event_id: event_id,
        }),
        ("CONFIRM_NEW_ENTITY", None, Some(selected_probability), None) => {
            Ok(IdentityCaseState::ConfirmedNew {
                resolution_id,
                resolution_event_id: event_id,
                selected_probability,
            })
        }
        ("MERGE_EXISTING_ENTITY", Some(target), Some(selected_probability), Some(merge)) => {
            let merge_id = core_merge(merge)?;
            let split = split_for_merge(transaction, merge_id).await?;
            let reversed_by = split
                .as_ref()
                .map(|row| row_uuid(row, 0).and_then(core_split))
                .transpose()?;
            Ok(IdentityCaseState::Merged {
                resolution_id,
                resolution_event_id: event_id,
                merge_id,
                target_entity_id: core_entity_id(target).map_err(IdentityWorkflowError::from)?,
                selected_probability,
                reversed_by,
            })
        }
        _ => Err(IdentityWorkflowError::InvalidStoredState),
    }
}

async fn resolution_row_for_hypothesis(
    transaction: &Transaction<'_>,
    hypothesis_id: HypothesisId,
) -> Result<Option<Row>, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT resolution_id, resolution_event_id, outcome,
                    selected_entity_id, selected_probability, merge_id, reason,
                    actor_id, recorded_at
             FROM engram.identity_resolution_outcomes
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND hypothesis_id = $1",
            &[&hypothesis_uuid(hypothesis_id)],
        )
        .await
        .map_err(map_workflow_db_error)
}

fn resolution_row_matches(
    row: &Row,
    command: &IdentityResolutionCommand,
    actor_id: ActorId,
) -> Result<bool, IdentityWorkflowError> {
    let resolution_id = core_resolution(row_uuid(row, 0)?)?;
    let event_id = core_event_id(row_uuid(row, 1)?).map_err(IdentityWorkflowError::from)?;
    let outcome = row
        .try_get::<_, String>(2)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let target = row
        .try_get::<_, Option<Uuid>>(3)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?
        .map(core_entity_id)
        .transpose()
        .map_err(IdentityWorkflowError::from)?;
    let reason = row
        .try_get::<_, String>(6)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)?;
    let stored_actor_id = core_actor_id(row_uuid(row, 7)?).map_err(IdentityWorkflowError::from)?;
    let expected = match command.outcome {
        HumanIdentityOutcome::RemainUnresolved => ("REMAIN_UNRESOLVED", None),
        HumanIdentityOutcome::ConfirmNewEntity => ("CONFIRM_NEW_ENTITY", None),
        HumanIdentityOutcome::MergeExistingEntity(entity_id) => {
            ("MERGE_EXISTING_ENTITY", Some(entity_id))
        }
    };
    Ok(resolution_id == command.resolution_id
        && event_id == command.resolution_event_id
        && (outcome.as_str(), target) == expected
        && stored_actor_id == actor_id
        && reason == command.reason)
}

async fn resolution_id_is_used(
    transaction: &Transaction<'_>,
    resolution_id: ResolutionId,
) -> Result<bool, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT 1 FROM engram.identity_resolution_outcomes
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND resolution_id = $1",
            &[&Uuid::from_bytes(resolution_id.into_bytes())],
        )
        .await
        .map(|row| row.is_some())
        .map_err(map_workflow_db_error)
}

async fn resolution_event_is_used(
    transaction: &Transaction<'_>,
    event_id: EventId,
) -> Result<bool, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT 1 FROM engram.identity_resolution_outcomes
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND resolution_event_id = $1",
            &[&event_uuid(event_id)],
        )
        .await
        .map(|row| row.is_some())
        .map_err(map_workflow_db_error)
}

async fn require_human_event(
    transaction: &Transaction<'_>,
    event_id: EventId,
    actor_id: ActorId,
) -> Result<Vec<EvidenceSegmentId>, IdentityWorkflowError> {
    let row = transaction
        .query_opt(
            "SELECT actor.actor_type
             FROM engram.events AS event
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = event.tenant_id
              AND admission.site_id = event.site_id
              AND admission.event_id = event.event_id
             JOIN engram.actors AS actor
               ON actor.tenant_id = event.tenant_id
              AND actor.site_id = event.site_id
              AND actor.actor_id = event.source_actor_id
             WHERE event.tenant_id = engram.current_tenant_id()
               AND event.site_id = engram.current_site_id()
               AND event.event_id = $1
               AND event.source_actor_id = $2",
            &[
                &event_uuid(event_id),
                &Uuid::from_bytes(actor_id.into_bytes()),
            ],
        )
        .await
        .map_err(map_workflow_db_error)?
        .ok_or(IdentityWorkflowError::NotFound)?;
    if row.try_get::<_, String>(0).ok().as_deref() != Some("HUMAN") {
        return Err(IdentityWorkflowError::InvalidRequest);
    }
    transaction
        .query(
            "SELECT evidence_segment_id
             FROM engram.event_evidence_segments
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND event_id = $1
             ORDER BY evidence_segment_id",
            &[&event_uuid(event_id)],
        )
        .await
        .map_err(map_workflow_db_error)?
        .iter()
        .map(|row| {
            row_uuid(row, 0).and_then(|value| {
                core_evidence_segment_id(value).map_err(IdentityWorkflowError::from)
            })
        })
        .collect()
}

async fn require_unresolved_projection(
    transaction: &Transaction<'_>,
    entity_id: EntityId,
    merge_target: Option<EntityId>,
    purpose: &str,
) -> Result<(), IdentityWorkflowError> {
    let mut projections = lock_entity_projections(transaction, [entity_id])
        .await
        .map_err(IdentityWorkflowError::from)?;
    let (status, purposes, target, current_merge) = projections
        .remove(&entity_id)
        .ok_or(IdentityWorkflowError::NotFound)?;
    if status == EntityStatus::Unresolved
        && target == merge_target
        && current_merge.is_none()
        && purposes.as_slice() == [purpose]
    {
        Ok(())
    } else {
        Err(IdentityWorkflowError::Conflict)
    }
}

async fn insert_resolution(
    transaction: &Transaction<'_>,
    resolution: &IdentityResolution,
    selected_entity_id: Option<EntityId>,
    merge_id: Option<MergeId>,
    reason: &str,
    purpose_scope: &[String],
) -> Result<(), IdentityWorkflowError> {
    let outcome = match resolution.outcome() {
        HumanIdentityOutcome::RemainUnresolved => "REMAIN_UNRESOLVED",
        HumanIdentityOutcome::ConfirmNewEntity => "CONFIRM_NEW_ENTITY",
        HumanIdentityOutcome::MergeExistingEntity(_) => "MERGE_EXISTING_ENTITY",
    };
    transaction
        .execute(
            "INSERT INTO engram.identity_resolution_outcomes (
                resolution_id, tenant_id, site_id, hypothesis_id,
                resolution_event_id, actor_id, outcome, selected_entity_id,
                selected_probability, merge_id, reason, purpose_scope
             ) VALUES ($1, engram.current_tenant_id(), engram.current_site_id(),
                       $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                &Uuid::from_bytes(resolution.resolution_id().into_bytes()),
                &hypothesis_uuid(resolution.hypothesis_id()),
                &event_uuid(resolution.resolution_event_id()),
                &Uuid::from_bytes(resolution.actor_id().into_bytes()),
                &outcome,
                &selected_entity_id.map(entity_uuid),
                &resolution.selected_probability(),
                &merge_id.map(merge_uuid),
                &reason,
                &purpose_scope,
            ],
        )
        .await
        .map_err(map_workflow_db_error)?;
    Ok(())
}

async fn insert_human_merge(
    transaction: &Transaction<'_>,
    merge: &EntityMerge,
    resolution_id: ResolutionId,
    purpose_scope: &[String],
) -> Result<(), IdentityWorkflowError> {
    let sources = merge.sources().copied().collect::<Vec<_>>();
    let expected_source_count =
        i32::try_from(sources.len()).map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    let expected_evidence_count = i32::try_from(merge.evidence_segment_ids().len())
        .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    let expected_claim_count = i32::try_from(merge.affected_claim_ids().len())
        .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    transaction
        .execute(
            "INSERT INTO engram.entity_merges (
                merge_id, tenant_id, site_id, source_hypothesis_id,
                target_entity_id, source_event_id, actor_id, confidence,
                merge_threshold, automatic_merge_tolerance,
                expected_source_count, expected_evidence_segment_count,
                expected_affected_claim_count, purpose_scope, decision_basis,
                resolution_id
             ) VALUES ($1, engram.current_tenant_id(), engram.current_site_id(),
                       $2, $3, $4, $5, $6, NULL, NULL, $7, $8, $9, $10,
                       'HUMAN', $11)",
            &[
                &merge_uuid(merge.merge_id()),
                &hypothesis_uuid(merge.source_hypothesis_id()),
                &entity_uuid(merge.target_entity_id()),
                &event_uuid(merge.source_event_id()),
                &Uuid::from_bytes(merge.actor_id().into_bytes()),
                &merge.confidence(),
                &expected_source_count,
                &expected_evidence_count,
                &expected_claim_count,
                &purpose_scope,
                &Uuid::from_bytes(resolution_id.into_bytes()),
            ],
        )
        .await
        .map_err(map_workflow_db_error)?;
    for source in &sources {
        transaction
            .execute(
                "INSERT INTO engram.entity_merge_sources (
                    tenant_id, site_id, merge_id, target_entity_id,
                    source_entity_id, prior_status, purpose_scope
                 ) VALUES (engram.current_tenant_id(), engram.current_site_id(),
                           $1, $2, $3, $4::text::engram.entity_status, $5)",
                &[
                    &merge_uuid(merge.merge_id()),
                    &entity_uuid(merge.target_entity_id()),
                    &entity_uuid(source.entity_id()),
                    &source.prior_status().as_str(),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_workflow_db_error)?;
    }
    insert_merge_lineage(
        transaction,
        merge,
        transaction_tenant(transaction).await?,
        purpose_scope,
    )
    .await
    .map_err(IdentityWorkflowError::from)
}

async fn insert_split(
    transaction: &Transaction<'_>,
    split: &EntitySplit,
    purpose_scope: &[String],
) -> Result<(), IdentityWorkflowError> {
    let target_count = i32::try_from(split.target_entity_ids().len())
        .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    let evidence_count = i32::try_from(split.evidence_segment_ids().len())
        .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    let claim_count = i32::try_from(split.affected_claim_ids().len())
        .map_err(|_| IdentityWorkflowError::InvalidRequest)?;
    transaction
        .execute(
            "INSERT INTO engram.entity_splits (
                split_id, tenant_id, site_id, source_entity_id,
                compensates_merge_id, source_event_id, actor_id, confidence,
                expected_target_count, expected_evidence_segment_count,
                expected_affected_claim_count, purpose_scope
             ) VALUES ($1, engram.current_tenant_id(), engram.current_site_id(),
                       $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                &Uuid::from_bytes(split.split_id().into_bytes()),
                &entity_uuid(split.source_entity_id()),
                &merge_uuid(split.reversed_merge_id()),
                &event_uuid(split.source_event_id()),
                &Uuid::from_bytes(split.actor_id().into_bytes()),
                &split.confidence(),
                &target_count,
                &evidence_count,
                &claim_count,
                &purpose_scope,
            ],
        )
        .await
        .map_err(map_workflow_db_error)?;
    insert_split_lineage(
        transaction,
        split,
        transaction_tenant(transaction).await?,
        purpose_scope,
    )
    .await
    .map_err(IdentityWorkflowError::from)
}

async fn transaction_tenant(transaction: &Transaction<'_>) -> Result<Uuid, IdentityWorkflowError> {
    transaction
        .query_one("SELECT engram.current_tenant_id()", &[])
        .await
        .map_err(map_workflow_db_error)?
        .try_get(0)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

async fn split_for_merge(
    transaction: &Transaction<'_>,
    merge_id: MergeId,
) -> Result<Option<Row>, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT split_id, source_event_id
             FROM engram.entity_splits
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND compensates_merge_id = $1",
            &[&merge_uuid(merge_id)],
        )
        .await
        .map_err(map_workflow_db_error)
}

async fn split_event_is_used(
    transaction: &Transaction<'_>,
    event_id: EventId,
) -> Result<bool, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT 1 FROM engram.entity_splits
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND source_event_id = $1",
            &[&event_uuid(event_id)],
        )
        .await
        .map(|row| row.is_some())
        .map_err(map_workflow_db_error)
}

async fn split_id_is_used(
    transaction: &Transaction<'_>,
    split_id: SplitId,
) -> Result<bool, IdentityWorkflowError> {
    transaction
        .query_opt(
            "SELECT 1 FROM engram.entity_splits
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND split_id = $1",
            &[&Uuid::from_bytes(split_id.into_bytes())],
        )
        .await
        .map(|row| row.is_some())
        .map_err(map_workflow_db_error)
}

async fn lock_workflow_ids(
    transaction: &Transaction<'_>,
    ids: impl IntoIterator<Item = Uuid>,
) -> Result<(), IdentityWorkflowError> {
    for id in ids.into_iter().collect::<BTreeSet<_>>() {
        transaction
            .query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 0))",
                &[&id],
            )
            .await
            .map_err(map_workflow_db_error)?;
    }
    Ok(())
}

async fn new_merge_id(transaction: &Transaction<'_>) -> Result<MergeId, IdentityWorkflowError> {
    core_merge(new_uuid(transaction).await?)
}

async fn new_uuid(transaction: &Transaction<'_>) -> Result<Uuid, IdentityWorkflowError> {
    transaction
        .query_one("SELECT uuidv7()", &[])
        .await
        .map_err(map_workflow_db_error)?
        .try_get(0)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn core_resolution(value: Uuid) -> Result<ResolutionId, IdentityWorkflowError> {
    ResolutionId::from_bytes(*value.as_bytes())
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn core_merge(value: Uuid) -> Result<MergeId, IdentityWorkflowError> {
    MergeId::from_bytes(*value.as_bytes()).map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn core_split(value: Uuid) -> Result<SplitId, IdentityWorkflowError> {
    SplitId::from_bytes(*value.as_bytes()).map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn core_site(value: Uuid) -> Result<SiteId, IdentityWorkflowError> {
    SiteId::from_bytes(*value.as_bytes()).map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn row_uuid(row: &Row, index: usize) -> Result<Uuid, IdentityWorkflowError> {
    row.try_get(index)
        .map_err(|_| IdentityWorkflowError::InvalidStoredState)
}

fn map_workflow_db_error(error: tokio_postgres::Error) -> IdentityWorkflowError {
    IdentityWorkflowError::from(map_db_error(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uuid(value: u8) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = value;
        Uuid::from_bytes(bytes)
    }

    #[test]
    fn commands_do_not_accept_actor_scope_or_human_confidence() {
        let command = IdentityResolutionCommand::new(
            ResolutionId::from_bytes(*uuid(4).as_bytes()).unwrap(),
            HypothesisId::from_bytes(*uuid(1).as_bytes()).unwrap(),
            EventId::from_bytes(*uuid(2).as_bytes()).unwrap(),
            HumanIdentityOutcome::RemainUnresolved,
            "ambiguous twin objects",
        )
        .unwrap();
        assert_eq!(command.outcome, HumanIdentityOutcome::RemainUnresolved);
    }

    #[test]
    fn registry_failures_map_to_stable_workflow_failures() {
        assert_eq!(
            IdentityWorkflowError::from(EntityRegistryError::AlreadyCompensated),
            IdentityWorkflowError::AlreadyCompensated
        );
        assert_eq!(
            IdentityWorkflowError::from(EntityRegistryError::InvalidStoredState),
            IdentityWorkflowError::InvalidStoredState
        );
    }

    #[test]
    fn sql_parameters_cast_through_builtin_driver_types() {
        let source = include_str!("mod.rs");
        let entity_status_cast = ["::text::engram.", "entity_status"].concat();
        let uuid_text_cast = ["::uuid::", "text"].concat();

        assert_eq!(source.matches(&entity_status_cast).count(), 2);
        assert_eq!(source.matches(&uuid_text_cast).count(), 1);
        for parameter in 1..=4 {
            assert!(!source.contains(&format!("${parameter}::engram.entity_status")));
        }
    }
}
