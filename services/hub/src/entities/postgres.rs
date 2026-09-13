//! Concrete `PostgreSQL` entity-registry adapter.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use engram_core::entity::{
    ActorId, ClaimId, Entity, EntityAlias, EntityId, EntityMerge, EntitySplit, EntityStatus,
    EntityType, EventId, EvidenceSegmentId, HumanIdentityOutcome, HypothesisId, IdentityCandidate,
    IdentityCandidateProbability, IdentityHypothesis, IdentityHypothesisStatus, IdentityResolution,
    MergeDecisionBasis, MergeId, MergePolicy, MergeSource, PrivacyScope, ProbabilityTolerance,
    ResolutionId, ScopeValue, SiteId,
};
use tokio_postgres::config::Host;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, Config, IsolationLevel, NoTls, Row, Transaction};
use uuid::Uuid;

use super::{EntityRegistryContext, EntityRegistryError};

const MAX_ENTITY_LIST_RESULTS: i64 = 256;

/// Half-open world-time interval for one versioned alias.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AliasValidity {
    valid_from: DateTime<Utc>,
    valid_until: Option<DateTime<Utc>>,
}

impl AliasValidity {
    /// Validates a finite-start, half-open alias interval.
    ///
    /// # Errors
    ///
    /// Returns [`EntityRegistryError::InvalidRequest`] when the end is not
    /// strictly later than the start.
    pub fn new(
        valid_from: DateTime<Utc>,
        valid_until: Option<DateTime<Utc>>,
    ) -> Result<Self, EntityRegistryError> {
        if valid_until.is_some_and(|end| end <= valid_from) {
            return Err(EntityRegistryError::InvalidRequest);
        }
        Ok(Self {
            valid_from,
            valid_until,
        })
    }
}

/// Persistent Entity registry. `PostgreSQL` details stay behind this interface.
pub struct EntityRegistry {
    client: Client,
    context: EntityRegistryContext,
    merge_policy: MergePolicy,
}

pub(crate) struct StoredIdentityHypothesis {
    pub(crate) hypothesis: IdentityHypothesis,
    automatic_merge_policy: MergePolicy,
}

impl StoredIdentityHypothesis {
    fn hypothesis_for_automatic_policy(
        &self,
        active_policy: MergePolicy,
        bound_policy: MergePolicy,
        binding_error: EntityRegistryError,
    ) -> Result<&IdentityHypothesis, EntityRegistryError> {
        validate_policy_binding(
            self.automatic_merge_policy,
            active_policy,
            bound_policy,
            binding_error,
        )?;
        Ok(&self.hypothesis)
    }

    fn hypothesis_for_recorded_policy(
        &self,
        bound_policy: MergePolicy,
        binding_error: EntityRegistryError,
    ) -> Result<&IdentityHypothesis, EntityRegistryError> {
        validate_recorded_policy_binding(self.automatic_merge_policy, bound_policy, binding_error)?;
        Ok(&self.hypothesis)
    }
}

fn validate_policy_binding(
    recorded_policy: MergePolicy,
    active_policy: MergePolicy,
    bound_policy: MergePolicy,
    binding_error: EntityRegistryError,
) -> Result<(), EntityRegistryError> {
    validate_recorded_policy_binding(recorded_policy, bound_policy, binding_error)?;
    if recorded_policy != active_policy {
        return Err(EntityRegistryError::Conflict);
    }
    Ok(())
}

fn validate_recorded_policy_binding(
    recorded_policy: MergePolicy,
    bound_policy: MergePolicy,
    binding_error: EntityRegistryError,
) -> Result<(), EntityRegistryError> {
    if recorded_policy != bound_policy {
        return Err(binding_error);
    }
    Ok(())
}

impl EntityRegistry {
    /// Opens the explicit no-TLS local-development candidate.
    ///
    /// # Errors
    ///
    /// Rejects non-loopback database endpoints and connection failures.
    pub async fn open_local_candidate(
        database_url: &str,
        context: EntityRegistryContext,
        merge_policy: MergePolicy,
    ) -> Result<Self, EntityRegistryError> {
        let config = local_database_config(database_url)?;
        let (client, connection) = config
            .connect(NoTls)
            .await
            .map_err(|_| EntityRegistryError::Database)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self {
            client,
            context,
            merge_policy,
        })
    }

    /// Creates one active or unresolved Entity, or returns the exact idempotent
    /// record when that identity already has the same durable projection.
    ///
    /// # Errors
    ///
    /// Returns a stable request, conflict, stored-state, or database error.
    pub async fn create_entity(&mut self, entity: &Entity) -> Result<Entity, EntityRegistryError> {
        validate_entity_request(&self.context, entity)?;
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let stored = create_entity_in_transaction(&transaction, &self.context, entity).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(stored)
    }

    /// Retrieves one Entity visible in the trusted transaction scope.
    ///
    /// # Errors
    ///
    /// Returns a stable database or stored-state error.
    pub async fn get_entity(
        &mut self,
        entity_id: EntityId,
    ) -> Result<Option<Entity>, EntityRegistryError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let row = transaction
            .query_opt(
                "SELECT entity_id, site_id, entity_type, status::text,
                        merge_target_entity_id, privacy_scope
                 FROM engram.entities
                 WHERE entity_id = $1
                   AND tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()",
                &[&entity_uuid(entity_id)],
            )
            .await
            .map_err(map_db_error)?;
        let entity = row.as_ref().map(entity_from_row).transpose()?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(entity)
    }

    /// Lists a deterministic bounded page of Entities in the trusted scope.
    ///
    /// # Errors
    ///
    /// Fails closed when the scope contains more than 256 rows or invalid
    /// legacy stored state.
    pub async fn list_entities(&mut self) -> Result<Vec<Entity>, EntityRegistryError> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let entities = list_entities_in_scoped_transaction(&transaction).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(entities)
    }

    /// Appends one scoped, versioned alias bound to an immutable source Event.
    ///
    /// # Errors
    ///
    /// Rejects cross-site aliases, invalid intervals, conflicts, and hidden
    /// source records without exposing which prerequisite was absent.
    pub async fn add_alias(
        &mut self,
        alias: &EntityAlias,
        validity: AliasValidity,
    ) -> Result<(), EntityRegistryError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        add_alias_in_transaction(&transaction, &self.context, alias, validity).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    /// Appends one complete unresolved hypothesis and all candidate/evidence
    /// lineage atomically. Exact semantic retries (candidate/evidence sets are
    /// unordered) succeed before checking mutable Entity projection state.
    ///
    /// # Errors
    ///
    /// Rejects resolved/rejected input in this candidate path and any hidden,
    /// cross-scope, conflicting, or invalid prerequisite.
    pub async fn record_hypothesis(
        &mut self,
        hypothesis: &IdentityHypothesis,
    ) -> Result<(), EntityRegistryError> {
        validate_hypothesis_request(&self.context, hypothesis)?;
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        record_hypothesis_in_transaction(
            &transaction,
            &self.context,
            self.merge_policy,
            hypothesis,
        )
        .await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    /// Applies one automatic merge derived from an exact stored unresolved
    /// hypothesis and the registry's configured policy.
    ///
    /// # Errors
    ///
    /// Fails closed for stale or hidden lineage, policy mismatch, target
    /// conflicts, and partial writes. The merge history and current source
    /// projection commit atomically.
    #[allow(
        clippy::too_many_lines,
        reason = "one transaction keeps merge history and projection visibly atomic"
    )]
    pub async fn apply_automatic_merge(
        &mut self,
        merge: &EntityMerge,
    ) -> Result<(), EntityRegistryError> {
        self.require_site(merge.site_id())?;
        if merge.automatic_merge_policy() != Some(self.merge_policy)
            || Uuid::from_bytes(merge.actor_id().into_bytes()) != self.context.actor_id
        {
            return Err(EntityRegistryError::InvalidRequest);
        }
        let expected_source_count = input_count(merge.sources().len())?;
        let expected_evidence_segment_count = input_count(merge.evidence_segment_ids().len())?;
        let expected_affected_claim_count = input_count(merge.affected_claim_ids().len())?;
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        transaction
            .query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 0))",
                &[&hypothesis_uuid(merge.source_hypothesis_id())],
            )
            .await
            .map_err(map_db_error)?;
        if transaction
            .query_opt(
                "SELECT 1 FROM engram.identity_resolution_outcomes
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND hypothesis_id = $1",
                &[&hypothesis_uuid(merge.source_hypothesis_id())],
            )
            .await
            .map_err(map_db_error)?
            .is_some()
        {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::Conflict);
        }
        let stored_hypothesis = load_hypothesis(&transaction, merge.source_hypothesis_id()).await?;
        let hypothesis = stored_hypothesis.hypothesis_for_automatic_policy(
            self.merge_policy,
            merge
                .automatic_merge_policy()
                .ok_or(EntityRegistryError::InvalidRequest)?,
            EntityRegistryError::InvalidRequest,
        )?;
        let validated = EntityMerge::new(
            merge.merge_id(),
            merge.source_event_id(),
            hypothesis,
            self.merge_policy,
            merge.site_id(),
            merge.sources().copied().collect(),
            merge.target_entity_id(),
            merge.evidence_segment_ids().copied().collect(),
            merge.actor_id(),
            merge.confidence(),
            merge.affected_claim_ids().copied().collect(),
        )
        .map_err(|_| EntityRegistryError::InvalidRequest)?;
        if &validated != merge {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::InvalidRequest);
        }
        let source = merge
            .sources()
            .next()
            .copied()
            .ok_or(EntityRegistryError::InvalidRequest)?;
        let entity_ids = merge
            .sources()
            .map(|source| entity_uuid(source.entity_id()))
            .chain(std::iter::once(entity_uuid(merge.target_entity_id())))
            .collect::<BTreeSet<_>>();
        let evidence_segment_ids = merge
            .evidence_segment_ids()
            .map(|id| Uuid::from_bytes(id.into_bytes()))
            .collect::<BTreeSet<_>>();
        let affected_claim_ids = merge
            .affected_claim_ids()
            .map(|id| Uuid::from_bytes(id.into_bytes()))
            .collect::<BTreeSet<_>>();
        require_visible_ids(&transaction, ScopedParent::Entity, &entity_ids).await?;
        require_visible_ids(
            &transaction,
            ScopedParent::Event,
            &BTreeSet::from([event_uuid(merge.source_event_id())]),
        )
        .await?;
        require_visible_ids(
            &transaction,
            ScopedParent::Actor,
            &BTreeSet::from([Uuid::from_bytes(merge.actor_id().into_bytes())]),
        )
        .await?;
        require_visible_ids(
            &transaction,
            ScopedParent::EvidenceSegment,
            &evidence_segment_ids,
        )
        .await?;
        require_visible_ids(&transaction, ScopedParent::Claim, &affected_claim_ids).await?;

        let mut locked_entities =
            lock_entity_projections(&transaction, [source.entity_id(), merge.target_entity_id()])
                .await?;
        let (source_status, source_purposes, source_merge_target, source_current_merge) =
            locked_entities
                .remove(&source.entity_id())
                .ok_or(EntityRegistryError::NotFound)?;
        if source_status != source.prior_status()
            || source_status != EntityStatus::Unresolved
            || source_purposes.as_slice() != [self.context.purpose.as_str()]
            || source_merge_target.is_some()
            || source_current_merge.is_some()
        {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::Conflict);
        }
        let (target_status, _, target_merge_target, target_current_merge) = locked_entities
            .remove(&merge.target_entity_id())
            .ok_or(EntityRegistryError::NotFound)?;
        if target_status != EntityStatus::Active
            || target_merge_target.is_some()
            || target_current_merge.is_some()
        {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::Conflict);
        }
        let expected_claims = affected_claims_for_source(&transaction, source.entity_id()).await?;
        let declared_claims = merge.affected_claim_ids().copied().collect::<BTreeSet<_>>();
        if expected_claims != declared_claims {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::InvalidRequest);
        }

        let merge_id = merge_uuid(merge.merge_id());
        let target_entity_id = entity_uuid(merge.target_entity_id());
        let purpose_scope = vec![self.context.purpose.clone()];
        transaction
            .execute(
                "INSERT INTO engram.entity_merges (
                    merge_id, tenant_id, site_id, source_hypothesis_id,
                    target_entity_id, source_event_id, actor_id, confidence,
                    merge_threshold, automatic_merge_tolerance,
                    expected_source_count, expected_evidence_segment_count,
                    expected_affected_claim_count, purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                    $13, $14
                 )",
                &[
                    &merge_id,
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &hypothesis_uuid(merge.source_hypothesis_id()),
                    &target_entity_id,
                    &event_uuid(merge.source_event_id()),
                    &Uuid::from_bytes(merge.actor_id().into_bytes()),
                    &merge.confidence(),
                    &self.merge_policy.threshold(),
                    &self.merge_policy.tolerance().get(),
                    &expected_source_count,
                    &expected_evidence_segment_count,
                    &expected_affected_claim_count,
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
        for source in merge.sources() {
            transaction
                .execute(
                    "INSERT INTO engram.entity_merge_sources (
                        tenant_id, site_id, merge_id, target_entity_id,
                        source_entity_id, prior_status, purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6::text::engram.entity_status, $7)",
                    &[
                        &self.context.tenant_id,
                        &self.context.site_id,
                        &merge_id,
                        &target_entity_id,
                        &entity_uuid(source.entity_id()),
                        &source.prior_status().as_str(),
                        &purpose_scope,
                    ],
                )
                .await
                .map_err(map_db_error)?;
        }
        insert_merge_lineage(&transaction, merge, self.context.tenant_id, &purpose_scope).await?;
        let updated = transaction
            .execute(
                "UPDATE engram.entities
                 SET status = 'MERGED', current_merge_id = $1,
                     merge_target_entity_id = $2
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND entity_id = $3
                   AND status = $4::text::engram.entity_status
                   AND merge_target_entity_id IS NULL
                   AND current_merge_id IS NULL",
                &[
                    &merge_id,
                    &target_entity_id,
                    &entity_uuid(source.entity_id()),
                    &source.prior_status().as_str(),
                ],
            )
            .await
            .map_err(map_db_error)?;
        if updated != 1 {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::Conflict);
        }
        transaction.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    /// Appends one exact compensating split and restores every merge source to
    /// its recorded prior status without deleting or rewriting history.
    ///
    /// # Errors
    ///
    /// Rejects stale, already-compensated, hidden, or inexact reversal input.
    #[allow(
        clippy::too_many_lines,
        reason = "one transaction keeps compensation history and restoration visibly atomic"
    )]
    pub async fn compensate_merge(
        &mut self,
        split: &EntitySplit,
    ) -> Result<(), EntityRegistryError> {
        self.require_site(split.site_id())?;
        if Uuid::from_bytes(split.actor_id().into_bytes()) != self.context.actor_id {
            return Err(EntityRegistryError::InvalidRequest);
        }
        let expected_target_count = input_count(split.target_entity_ids().len())?;
        let expected_evidence_segment_count = input_count(split.evidence_segment_ids().len())?;
        let expected_affected_claim_count = input_count(split.affected_claim_ids().len())?;
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let reversed_merge = load_merge(&transaction, split.reversed_merge_id()).await?;
        let validated = EntitySplit::compensate(
            split.split_id(),
            split.source_event_id(),
            split.site_id(),
            &reversed_merge,
            split.source_entity_id(),
            split.target_entity_ids().copied().collect(),
            split.evidence_segment_ids().copied().collect(),
            split.actor_id(),
            split.confidence(),
            split.affected_claim_ids().copied().collect(),
        )
        .map_err(|_| EntityRegistryError::InvalidRequest)?;
        if &validated != split {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::InvalidRequest);
        }
        let compensation_entity_ids =
            compensation_entity_ids(split.source_entity_id(), split.target_entity_ids().copied());
        let entity_ids = compensation_entity_ids
            .iter()
            .copied()
            .map(entity_uuid)
            .collect::<BTreeSet<_>>();
        let evidence_segment_ids = split
            .evidence_segment_ids()
            .map(|id| Uuid::from_bytes(id.into_bytes()))
            .collect::<BTreeSet<_>>();
        let affected_claim_ids = split
            .affected_claim_ids()
            .map(|id| Uuid::from_bytes(id.into_bytes()))
            .collect::<BTreeSet<_>>();
        require_visible_ids(&transaction, ScopedParent::Entity, &entity_ids).await?;
        require_visible_ids(
            &transaction,
            ScopedParent::Event,
            &BTreeSet::from([event_uuid(split.source_event_id())]),
        )
        .await?;
        require_visible_ids(
            &transaction,
            ScopedParent::Actor,
            &BTreeSet::from([Uuid::from_bytes(split.actor_id().into_bytes())]),
        )
        .await?;
        require_visible_ids(
            &transaction,
            ScopedParent::EvidenceSegment,
            &evidence_segment_ids,
        )
        .await?;
        require_visible_ids(&transaction, ScopedParent::Claim, &affected_claim_ids).await?;
        let original_claims = reversed_merge
            .affected_claim_ids()
            .copied()
            .collect::<BTreeSet<_>>();
        let mut locked_entities =
            lock_entity_projections(&transaction, compensation_entity_ids).await?;
        let (target_status, target_purposes, target_merge_target, target_current_merge) =
            locked_entities
                .remove(&split.source_entity_id())
                .ok_or(EntityRegistryError::NotFound)?;
        if target_status != EntityStatus::Active
            || target_purposes.as_slice() != [self.context.purpose.as_str()]
            || target_merge_target.is_some()
            || target_current_merge.is_some()
        {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::Conflict);
        }
        for source in reversed_merge.sources() {
            let (status, purposes, merge_target, current_merge) = locked_entities
                .remove(&source.entity_id())
                .ok_or(EntityRegistryError::NotFound)?;
            if status != EntityStatus::Merged
                || purposes.as_slice() != [self.context.purpose.as_str()]
                || merge_target != Some(reversed_merge.target_entity_id())
                || current_merge != Some(reversed_merge.merge_id())
                || affected_claims_for_source(&transaction, source.entity_id()).await?
                    != original_claims
            {
                transaction.rollback().await.map_err(map_db_error)?;
                return Err(EntityRegistryError::Conflict);
            }
        }
        let merge_id = merge_uuid(split.reversed_merge_id());
        if transaction
            .query_opt(
                "SELECT 1 FROM engram.entity_splits
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND compensates_merge_id = $1",
                &[&merge_id],
            )
            .await
            .map_err(map_db_error)?
            .is_some()
        {
            transaction.rollback().await.map_err(map_db_error)?;
            return Err(EntityRegistryError::AlreadyCompensated);
        }
        let split_id = Uuid::from_bytes(split.split_id().into_bytes());
        let source_entity_id = entity_uuid(split.source_entity_id());
        let purpose_scope = vec![self.context.purpose.clone()];
        transaction
            .execute(
                "INSERT INTO engram.entity_splits (
                    split_id, tenant_id, site_id, source_entity_id,
                    compensates_merge_id, source_event_id, actor_id, confidence,
                    expected_target_count, expected_evidence_segment_count,
                    expected_affected_claim_count, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
                &[
                    &split_id,
                    &self.context.tenant_id,
                    &self.context.site_id,
                    &source_entity_id,
                    &merge_id,
                    &event_uuid(split.source_event_id()),
                    &Uuid::from_bytes(split.actor_id().into_bytes()),
                    &split.confidence(),
                    &expected_target_count,
                    &expected_evidence_segment_count,
                    &expected_affected_claim_count,
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_split_db_error)?;
        insert_split_lineage(&transaction, split, self.context.tenant_id, &purpose_scope).await?;
        for source in reversed_merge.sources() {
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
                        &source_entity_id,
                        &merge_id,
                    ],
                )
                .await
                .map_err(map_db_error)?;
            if updated != 1 {
                transaction.rollback().await.map_err(map_db_error)?;
                return Err(EntityRegistryError::Conflict);
            }
        }
        transaction.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    fn require_site(&self, site_id: SiteId) -> Result<(), EntityRegistryError> {
        if site_uuid(site_id) == self.context.site_id {
            Ok(())
        } else {
            Err(EntityRegistryError::InvalidRequest)
        }
    }
}

/// Creates one Entity in a caller-owned transaction without committing it.
///
/// The caller must install this authenticated context with `scope_transaction`
/// and must roll back the whole transaction on error. No external identity is
/// inferred or allocated here; all canonical creation guards remain in this owner.
pub(crate) async fn create_entity_in_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
    entity: &Entity,
) -> Result<Entity, EntityRegistryError> {
    validate_entity_request(context, entity)?;
    require_visible_ids(
        transaction,
        ScopedParent::Site,
        &BTreeSet::from([context.site_id]),
    )
    .await?;
    require_visible_ids(
        transaction,
        ScopedParent::Actor,
        &BTreeSet::from([context.actor_id]),
    )
    .await?;
    let entity_id = entity_uuid(entity.entity_id());
    let site_id = site_uuid(entity.site_id());
    let privacy_scope = scope_strings(entity.privacy_scope());
    let purpose_scope = vec![context.purpose.clone()];
    let inserted = transaction
        .query_opt(
            "INSERT INTO engram.entities (
                entity_id, tenant_id, site_id, entity_type, status,
                privacy_scope, purpose_scope
             ) VALUES ($1, $2, $3, $4, $5::text::engram.entity_status, $6, $7)
             ON CONFLICT (entity_id) DO NOTHING
             RETURNING entity_id, site_id, entity_type, status::text,
                       merge_target_entity_id, privacy_scope",
            &[
                &entity_id,
                &context.tenant_id,
                &site_id,
                &entity.entity_type().as_str(),
                &entity.status().as_str(),
                &privacy_scope,
                &purpose_scope,
            ],
        )
        .await
        .map_err(map_db_error)?;
    let stored = if let Some(row) = inserted {
        entity_from_row(&row)?
    } else {
        let row = transaction
            .query_opt(
                "SELECT entity_id, site_id, entity_type, status::text,
                        merge_target_entity_id, privacy_scope
                 FROM engram.entities
                 WHERE entity_id = $1
                   AND tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()",
                &[&entity_id],
            )
            .await
            .map_err(map_db_error)?
            .ok_or(EntityRegistryError::Conflict)?;
        entity_from_row(&row)?
    };
    if &stored != entity {
        return Err(EntityRegistryError::Conflict);
    }
    Ok(stored)
}

/// Records the complete hypothesis and its lineage in a caller-owned transaction.
///
/// The caller must use READ COMMITTED, install this authenticated context with
/// `scope_transaction`, and roll back the whole transaction on error. Current
/// parent visibility precedes exact retry; mutable projection guards follow it.
/// Success is not a durable receipt until the caller commits.
#[allow(
    clippy::too_many_lines,
    reason = "one transaction stores the complete normalized hypothesis and lineage"
)]
pub(crate) async fn record_hypothesis_in_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
    merge_policy: MergePolicy,
    hypothesis: &IdentityHypothesis,
) -> Result<(), EntityRegistryError> {
    let (expected_candidate_count, expected_evidence_segment_count) =
        validate_hypothesis_request(context, hypothesis)?;
    let entity_ids = std::iter::once(entity_uuid(hypothesis.observed_entity_id()))
        .chain(hypothesis.candidates().filter_map(|candidate| {
            if let IdentityCandidate::Known(entity_id) = candidate.candidate() {
                Some(entity_uuid(entity_id))
            } else {
                None
            }
        }))
        .collect::<BTreeSet<_>>();
    let evidence_segment_ids = hypothesis
        .evidence_segment_ids()
        .map(|id| Uuid::from_bytes(id.into_bytes()))
        .collect::<BTreeSet<_>>();
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 0))",
            &[&hypothesis_uuid(hypothesis.hypothesis_id())],
        )
        .await
        .map_err(map_db_error)?;
    require_visible_ids(transaction, ScopedParent::Entity, &entity_ids).await?;
    require_visible_ids(
        transaction,
        ScopedParent::Event,
        &BTreeSet::from([event_uuid(hypothesis.observation_event_id())]),
    )
    .await?;
    require_visible_ids(
        transaction,
        ScopedParent::Actor,
        &BTreeSet::from([Uuid::from_bytes(
            hypothesis.proposed_by_actor_id().into_bytes(),
        )]),
    )
    .await?;
    require_visible_ids(
        transaction,
        ScopedParent::EvidenceSegment,
        &evidence_segment_ids,
    )
    .await?;
    match load_hypothesis(transaction, hypothesis.hypothesis_id()).await {
        Ok(stored) => {
            if stored.automatic_merge_policy != merge_policy
                || !same_hypothesis(&stored.hypothesis, hypothesis)
            {
                return Err(EntityRegistryError::Conflict);
            }
            return Ok(());
        }
        Err(EntityRegistryError::NotFound) => {}
        Err(error) => return Err(error),
    }
    if lock_entity_projection(transaction, hypothesis.observed_entity_id())
        .await?
        .0
        != EntityStatus::Unresolved
        || hypothesis.candidates().any(|candidate| {
            candidate.candidate() == IdentityCandidate::Known(hypothesis.observed_entity_id())
        })
    {
        return Err(EntityRegistryError::InvalidRequest);
    }
    let purpose_scope = vec![context.purpose.clone()];
    let hypothesis_id = Uuid::from_bytes(hypothesis.hypothesis_id().into_bytes());
    transaction
        .execute(
            "INSERT INTO engram.identity_hypotheses (
                hypothesis_id, tenant_id, site_id, observed_entity_id,
                observation_event_id, proposed_by_actor_id, status,
                probability_tolerance, automatic_merge_threshold,
                automatic_merge_tolerance, expected_candidate_count,
                expected_evidence_segment_count, purpose_scope
             ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                $13
             )",
            &[
                &hypothesis_id,
                &context.tenant_id,
                &context.site_id,
                &entity_uuid(hypothesis.observed_entity_id()),
                &event_uuid(hypothesis.observation_event_id()),
                &Uuid::from_bytes(hypothesis.proposed_by_actor_id().into_bytes()),
                &hypothesis.status().as_str(),
                &hypothesis.probability_tolerance().get(),
                &merge_policy.threshold(),
                &merge_policy.tolerance().get(),
                &expected_candidate_count,
                &expected_evidence_segment_count,
                &purpose_scope,
            ],
        )
        .await
        .map_err(map_db_error)?;
    for candidate in hypothesis.candidates() {
        let (candidate_entity_id, new_entity) = match candidate.candidate() {
            IdentityCandidate::Known(entity_id) => (Some(entity_uuid(entity_id)), false),
            IdentityCandidate::NewEntity => (None, true),
        };
        transaction
            .execute(
                "INSERT INTO engram.identity_hypothesis_candidates (
                    tenant_id, site_id, hypothesis_id, candidate_entity_id,
                    new_entity, probability, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                &[
                    &context.tenant_id,
                    &context.site_id,
                    &hypothesis_id,
                    &candidate_entity_id,
                    &new_entity,
                    &candidate.probability(),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    for evidence_segment_id in hypothesis.evidence_segment_ids() {
        transaction
            .execute(
                "INSERT INTO engram.identity_hypothesis_evidence_segments (
                    tenant_id, site_id, hypothesis_id, evidence_segment_id,
                    purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5)",
                &[
                    &context.tenant_id,
                    &context.site_id,
                    &hypothesis_id,
                    &Uuid::from_bytes(evidence_segment_id.into_bytes()),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

fn validate_entity_request(
    context: &EntityRegistryContext,
    entity: &Entity,
) -> Result<(), EntityRegistryError> {
    if site_uuid(entity.site_id()) != context.site_id
        || !matches!(
            entity.status(),
            EntityStatus::Active | EntityStatus::Unresolved
        )
        || entity.merge_target().is_some()
    {
        return Err(EntityRegistryError::InvalidRequest);
    }
    Ok(())
}

fn validate_hypothesis_request(
    context: &EntityRegistryContext,
    hypothesis: &IdentityHypothesis,
) -> Result<(i32, i32), EntityRegistryError> {
    if hypothesis.status() != IdentityHypothesisStatus::Unresolved
        || Uuid::from_bytes(hypothesis.proposed_by_actor_id().into_bytes()) != context.actor_id
    {
        return Err(EntityRegistryError::InvalidRequest);
    }
    Ok((
        input_count(hypothesis.candidates().len())?,
        input_count(hypothesis.evidence_segment_ids().len())?,
    ))
}

/// Lists the deterministic bounded Entity projection from a caller-owned,
/// already scoped `PostgreSQL` transaction.
///
/// The caller owns transaction isolation, read-only mode, RLS scope, and
/// commit or rollback. This composition seam lets another Hub consumer share
/// the registry's exact projection and bound without reopening its database.
///
/// # Errors
///
/// Fails closed when the visible scope contains more than 256 rows, storage is
/// unavailable, or any row cannot be rehydrated as a canonical Entity.
pub async fn list_entities_in_scoped_transaction(
    transaction: &Transaction<'_>,
) -> Result<Vec<Entity>, EntityRegistryError> {
    let rows = transaction
        .query(
            "SELECT entity_id, site_id, entity_type, status::text,
                    merge_target_entity_id, privacy_scope
             FROM engram.entities
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
             ORDER BY entity_id
             LIMIT $1",
            &[&(MAX_ENTITY_LIST_RESULTS + 1)],
        )
        .await
        .map_err(map_db_error)?;
    if i64::try_from(rows.len()).map_err(|_| EntityRegistryError::InvalidStoredState)?
        > MAX_ENTITY_LIST_RESULTS
    {
        return Err(EntityRegistryError::InvalidRequest);
    }
    rows.iter().map(entity_from_row).collect()
}

pub(crate) fn same_hypothesis(left: &IdentityHypothesis, right: &IdentityHypothesis) -> bool {
    let ordered_candidates = |hypothesis: &IdentityHypothesis| {
        let mut candidates = hypothesis.candidates().copied().collect::<Vec<_>>();
        candidates.sort_by_key(IdentityCandidateProbability::candidate);
        candidates
    };
    left.hypothesis_id() == right.hypothesis_id()
        && left.observation_event_id() == right.observation_event_id()
        && left.observed_entity_id() == right.observed_entity_id()
        && left.proposed_by_actor_id() == right.proposed_by_actor_id()
        && left.status() == right.status()
        && left.probability_tolerance() == right.probability_tolerance()
        && ordered_candidates(left) == ordered_candidates(right)
        && left.evidence_segment_ids().collect::<BTreeSet<_>>()
            == right.evidence_segment_ids().collect::<BTreeSet<_>>()
}

#[derive(Clone, Copy)]
enum ScopedParent {
    Actor,
    Claim,
    Entity,
    Event,
    EvidenceSegment,
    Site,
}

impl ScopedParent {
    const fn query(self) -> &'static str {
        match self {
            Self::Actor => {
                "SELECT actor_id FROM engram.actors
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND actor_id = ANY($1::uuid[])"
            }
            Self::Claim => {
                "SELECT claim_id FROM engram.claims
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND claim_id = ANY($1::uuid[])"
            }
            Self::Entity => {
                "SELECT entity_id FROM engram.entities
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND entity_id = ANY($1::uuid[])"
            }
            Self::Event => {
                "SELECT event_id FROM engram.events
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = ANY($1::uuid[])"
            }
            Self::EvidenceSegment => {
                "SELECT evidence_segment_id FROM engram.evidence_segments
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND evidence_segment_id = ANY($1::uuid[])"
            }
            Self::Site => {
                "SELECT site_id FROM engram.sites
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND site_id = ANY($1::uuid[])"
            }
        }
    }
}

async fn require_visible_ids(
    transaction: &Transaction<'_>,
    parent: ScopedParent,
    expected: &BTreeSet<Uuid>,
) -> Result<(), EntityRegistryError> {
    if expected.is_empty() {
        return Ok(());
    }
    let requested = expected.iter().copied().collect::<Vec<_>>();
    let visible = transaction
        .query(parent.query(), &[&requested])
        .await
        .map_err(map_db_error)?
        .iter()
        .map(|row| {
            row.try_get::<_, Uuid>(0)
                .map_err(|_| EntityRegistryError::InvalidStoredState)
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if &visible == expected {
        Ok(())
    } else {
        Err(EntityRegistryError::NotFound)
    }
}

fn input_count(count: usize) -> Result<i32, EntityRegistryError> {
    i32::try_from(count).map_err(|_| EntityRegistryError::InvalidRequest)
}

fn stored_count(row: &Row, index: usize) -> Result<usize, EntityRegistryError> {
    row.try_get::<_, i32>(index)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|count| {
            usize::try_from(count).map_err(|_| EntityRegistryError::InvalidStoredState)
        })
}

#[allow(
    clippy::too_many_lines,
    reason = "rehydration validates the complete normalized hypothesis and cardinalities"
)]
pub(crate) async fn load_hypothesis(
    transaction: &Transaction<'_>,
    hypothesis_id: HypothesisId,
) -> Result<StoredIdentityHypothesis, EntityRegistryError> {
    let hypothesis_uuid = hypothesis_uuid(hypothesis_id);
    let header = transaction
        .query_opt(
            "SELECT observation_event_id, observed_entity_id,
                    proposed_by_actor_id, status, probability_tolerance,
                    automatic_merge_threshold, automatic_merge_tolerance,
                    expected_candidate_count, expected_evidence_segment_count
             FROM engram.identity_hypotheses
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND hypothesis_id = $1",
            &[&hypothesis_uuid],
        )
        .await
        .map_err(map_db_error)?
        .ok_or(EntityRegistryError::NotFound)?;
    let observation_event_id = header
        .try_get::<_, Uuid>(0)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_event_id)?;
    let observed_entity_id = header
        .try_get::<_, Uuid>(1)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_entity_id)?;
    let proposed_by_actor_id = header
        .try_get::<_, Uuid>(2)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_actor_id)?;
    let status = header
        .try_get::<_, String>(3)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|value| {
            IdentityHypothesisStatus::try_from(value.as_str())
                .map_err(|_| EntityRegistryError::InvalidStoredState)
        })?;
    let normalization_tolerance = header
        .try_get::<_, f64>(4)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|value| {
            ProbabilityTolerance::new(value).map_err(|_| EntityRegistryError::InvalidStoredState)
        })?;
    let automatic_merge_threshold = header
        .try_get::<_, f64>(5)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let automatic_merge_tolerance = header
        .try_get::<_, f64>(6)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|value| {
            ProbabilityTolerance::new(value).map_err(|_| EntityRegistryError::InvalidStoredState)
        })?;
    let automatic_merge_policy =
        MergePolicy::new(automatic_merge_threshold, automatic_merge_tolerance)
            .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let expected_candidate_count = stored_count(&header, 7)?;
    let expected_evidence_segment_count = stored_count(&header, 8)?;
    let candidate_rows = transaction
        .query(
            "SELECT candidate_entity_id, new_entity, probability
             FROM engram.identity_hypothesis_candidates
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND hypothesis_id = $1
             ORDER BY new_entity, candidate_entity_id NULLS LAST",
            &[&hypothesis_uuid],
        )
        .await
        .map_err(map_db_error)?;
    let mut candidates = Vec::with_capacity(candidate_rows.len());
    for row in candidate_rows {
        let candidate_entity_id = row
            .try_get::<_, Option<Uuid>>(0)
            .map_err(|_| EntityRegistryError::InvalidStoredState)?;
        let new_entity = row
            .try_get::<_, bool>(1)
            .map_err(|_| EntityRegistryError::InvalidStoredState)?;
        let candidate = match (candidate_entity_id, new_entity) {
            (Some(entity_id), false) => IdentityCandidate::Known(core_entity_id(entity_id)?),
            (None, true) => IdentityCandidate::NewEntity,
            _ => return Err(EntityRegistryError::InvalidStoredState),
        };
        let probability = row
            .try_get::<_, f64>(2)
            .map_err(|_| EntityRegistryError::InvalidStoredState)?;
        candidates.push(
            IdentityCandidateProbability::new(candidate, probability)
                .map_err(|_| EntityRegistryError::InvalidStoredState)?,
        );
    }
    let evidence_rows = transaction
        .query(
            "SELECT evidence_segment_id
             FROM engram.identity_hypothesis_evidence_segments
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND hypothesis_id = $1
             ORDER BY evidence_segment_id",
            &[&hypothesis_uuid],
        )
        .await
        .map_err(map_db_error)?;
    let evidence = evidence_rows
        .iter()
        .map(|row| {
            row.try_get::<_, Uuid>(0)
                .map_err(|_| EntityRegistryError::InvalidStoredState)
                .and_then(core_evidence_segment_id)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if candidates.len() != expected_candidate_count
        || evidence.len() != expected_evidence_segment_count
    {
        return Err(EntityRegistryError::InvalidStoredState);
    }
    let hypothesis = IdentityHypothesis::new(
        hypothesis_id,
        observation_event_id,
        observed_entity_id,
        proposed_by_actor_id,
        status,
        candidates,
        evidence,
        normalization_tolerance,
    )
    .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    Ok(StoredIdentityHypothesis {
        hypothesis,
        automatic_merge_policy,
    })
}

#[allow(
    clippy::too_many_lines,
    reason = "rehydration validates every normalized merge lineage relation together"
)]
pub(crate) async fn load_merge(
    transaction: &Transaction<'_>,
    merge_id: MergeId,
) -> Result<EntityMerge, EntityRegistryError> {
    let merge_uuid = merge_uuid(merge_id);
    let header = transaction
        .query_opt(
            "SELECT site_id, source_hypothesis_id, target_entity_id,
                    source_event_id, actor_id, confidence, decision_basis,
                    resolution_id, merge_threshold, automatic_merge_tolerance, expected_source_count,
                    expected_evidence_segment_count,
                    expected_affected_claim_count
             FROM engram.entity_merges
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND merge_id = $1",
            &[&merge_uuid],
        )
        .await
        .map_err(map_db_error)?
        .ok_or(EntityRegistryError::NotFound)?;
    let site_id = header
        .try_get::<_, Uuid>(0)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_site_id)?;
    let hypothesis_id = header
        .try_get::<_, Uuid>(1)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_hypothesis_id)?;
    let target_entity_id = header
        .try_get::<_, Uuid>(2)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_entity_id)?;
    let source_event_id = header
        .try_get::<_, Uuid>(3)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_event_id)?;
    let actor_id = header
        .try_get::<_, Uuid>(4)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(core_actor_id)?;
    let confidence = header
        .try_get::<_, f64>(5)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let decision_basis = match header
        .try_get::<_, String>(6)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .as_str()
    {
        "AUTOMATIC" => MergeDecisionBasis::Automatic,
        "HUMAN" => MergeDecisionBasis::Human,
        _ => return Err(EntityRegistryError::InvalidStoredState),
    };
    let resolution_id = header
        .try_get::<_, Option<Uuid>>(7)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .map(|value| {
            ResolutionId::from_bytes(*value.as_bytes())
                .map_err(|_| EntityRegistryError::InvalidStoredState)
        })
        .transpose()?;
    let threshold = header
        .try_get::<_, Option<f64>>(8)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let tolerance = header
        .try_get::<_, Option<f64>>(9)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .map(|value| {
            ProbabilityTolerance::new(value).map_err(|_| EntityRegistryError::InvalidStoredState)
        })
        .transpose()?;
    let policy = match (threshold, tolerance) {
        (Some(threshold), Some(tolerance)) => Some(
            MergePolicy::new(threshold, tolerance)
                .map_err(|_| EntityRegistryError::InvalidStoredState)?,
        ),
        (None, None) => None,
        _ => return Err(EntityRegistryError::InvalidStoredState),
    };
    let expected_source_count = stored_count(&header, 10)?;
    let expected_evidence_segment_count = stored_count(&header, 11)?;
    let expected_affected_claim_count = stored_count(&header, 12)?;
    let stored_hypothesis = load_hypothesis(transaction, hypothesis_id).await?;
    let hypothesis = &stored_hypothesis.hypothesis;
    let source_rows = transaction
        .query(
            "SELECT source_entity_id, prior_status::text
             FROM engram.entity_merge_sources
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND merge_id = $1
             ORDER BY source_entity_id",
            &[&merge_uuid],
        )
        .await
        .map_err(map_db_error)?;
    let mut sources = Vec::with_capacity(source_rows.len());
    for row in source_rows {
        let entity_id = row
            .try_get::<_, Uuid>(0)
            .map_err(|_| EntityRegistryError::InvalidStoredState)
            .and_then(core_entity_id)?;
        let prior_status = row
            .try_get::<_, String>(1)
            .map_err(|_| EntityRegistryError::InvalidStoredState)
            .and_then(|value| {
                EntityStatus::try_from(value.as_str())
                    .map_err(|_| EntityRegistryError::InvalidStoredState)
            })?;
        sources.push(
            MergeSource::new(entity_id, prior_status)
                .map_err(|_| EntityRegistryError::InvalidStoredState)?,
        );
    }
    let evidence = load_uuid_members(
        transaction,
        "entity_merge_evidence_segments",
        "evidence_segment_id",
        "merge_id",
        merge_uuid,
    )
    .await?
    .into_iter()
    .map(core_evidence_segment_id)
    .collect::<Result<Vec<_>, _>>()?;
    let claims = load_uuid_members(
        transaction,
        "entity_merge_affected_claims",
        "claim_id",
        "merge_id",
        merge_uuid,
    )
    .await?
    .into_iter()
    .map(core_claim_id)
    .collect::<Result<Vec<_>, _>>()?;
    if sources.len() != expected_source_count
        || evidence.len() != expected_evidence_segment_count
        || claims.len() != expected_affected_claim_count
    {
        return Err(EntityRegistryError::InvalidStoredState);
    }
    match (decision_basis, resolution_id, policy) {
        (MergeDecisionBasis::Automatic, None, Some(policy)) => {
            let hypothesis = stored_hypothesis
                .hypothesis_for_recorded_policy(policy, EntityRegistryError::InvalidStoredState)?;
            EntityMerge::new(
                merge_id,
                source_event_id,
                hypothesis,
                policy,
                site_id,
                sources,
                target_entity_id,
                evidence,
                actor_id,
                confidence,
                claims,
            )
            .map_err(|_| EntityRegistryError::InvalidStoredState)
        }
        (MergeDecisionBasis::Human, Some(resolution_id), None) => {
            let resolution_uuid = Uuid::from_bytes(resolution_id.into_bytes());
            let linked = transaction
                .query_opt(
                    "SELECT selected_probability
                     FROM engram.identity_resolution_outcomes
                     WHERE tenant_id = engram.current_tenant_id()
                       AND site_id = engram.current_site_id()
                       AND resolution_id = $1
                       AND hypothesis_id = $2
                       AND resolution_event_id = $3
                       AND actor_id = $4
                       AND outcome = 'MERGE_EXISTING_ENTITY'
                       AND selected_entity_id = $5
                       AND merge_id = $6",
                    &[
                        &resolution_uuid,
                        &hypothesis_uuid(hypothesis_id),
                        &event_uuid(source_event_id),
                        &Uuid::from_bytes(actor_id.into_bytes()),
                        &entity_uuid(target_entity_id),
                        &merge_uuid,
                    ],
                )
                .await
                .map_err(map_db_error)?
                .ok_or(EntityRegistryError::InvalidStoredState)?;
            let selected_probability = linked
                .try_get::<_, f64>(0)
                .map_err(|_| EntityRegistryError::InvalidStoredState)?;
            if selected_probability.to_bits() != confidence.to_bits() {
                return Err(EntityRegistryError::InvalidStoredState);
            }
            let resolution = IdentityResolution::new(
                resolution_id,
                source_event_id,
                actor_id,
                hypothesis,
                HumanIdentityOutcome::MergeExistingEntity(target_entity_id),
            )
            .map_err(|_| EntityRegistryError::InvalidStoredState)?;
            EntityMerge::human(
                merge_id,
                &resolution,
                hypothesis,
                site_id,
                sources,
                evidence,
                claims,
            )
            .map_err(|_| EntityRegistryError::InvalidStoredState)
        }
        _ => Err(EntityRegistryError::InvalidStoredState),
    }
}

async fn load_uuid_members(
    transaction: &Transaction<'_>,
    table: &str,
    value_column: &str,
    parent_column: &str,
    parent_id: Uuid,
) -> Result<Vec<Uuid>, EntityRegistryError> {
    let allowed = matches!(
        (table, value_column, parent_column),
        (
            "entity_merge_evidence_segments",
            "evidence_segment_id",
            "merge_id"
        ) | ("entity_merge_affected_claims", "claim_id", "merge_id")
    );
    if !allowed {
        return Err(EntityRegistryError::InvalidRequest);
    }
    let sql = format!(
        "SELECT {value_column} FROM engram.{table}
         WHERE tenant_id = engram.current_tenant_id()
           AND site_id = engram.current_site_id()
           AND {parent_column} = $1
         ORDER BY {value_column}"
    );
    transaction
        .query(&sql, &[&parent_id])
        .await
        .map_err(map_db_error)?
        .iter()
        .map(|row| {
            row.try_get(0)
                .map_err(|_| EntityRegistryError::InvalidStoredState)
        })
        .collect()
}

async fn lock_entity_projection(
    transaction: &Transaction<'_>,
    entity_id: EntityId,
) -> Result<(EntityStatus, Vec<String>, Option<EntityId>, Option<MergeId>), EntityRegistryError> {
    let row = transaction
        .query_opt(
            "SELECT status::text, purpose_scope, merge_target_entity_id, current_merge_id
             FROM engram.entities
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND entity_id = $1
             FOR UPDATE",
            &[&entity_uuid(entity_id)],
        )
        .await
        .map_err(map_db_error)?
        .ok_or(EntityRegistryError::NotFound)?;
    let status = row
        .try_get::<_, String>(0)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let purpose_scope = row
        .try_get::<_, Vec<String>>(1)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let status = EntityStatus::try_from(status.as_str())
        .map_err(|_| EntityRegistryError::InvalidStoredState)?;
    let merge_target = row
        .try_get::<_, Option<Uuid>>(2)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .map(core_entity_id)
        .transpose()?;
    let current_merge = row
        .try_get::<_, Option<Uuid>>(3)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .map(core_merge_id)
        .transpose()?;
    Ok((status, purpose_scope, merge_target, current_merge))
}

fn ordered_entity_ids(entity_ids: impl IntoIterator<Item = EntityId>) -> Vec<EntityId> {
    entity_ids
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn compensation_entity_ids(
    source_entity_id: EntityId,
    target_entity_ids: impl IntoIterator<Item = EntityId>,
) -> Vec<EntityId> {
    ordered_entity_ids(std::iter::once(source_entity_id).chain(target_entity_ids))
}

pub(crate) async fn lock_entity_projections(
    transaction: &Transaction<'_>,
    entity_ids: impl IntoIterator<Item = EntityId>,
) -> Result<
    BTreeMap<EntityId, (EntityStatus, Vec<String>, Option<EntityId>, Option<MergeId>)>,
    EntityRegistryError,
> {
    let mut projections = BTreeMap::new();
    for entity_id in ordered_entity_ids(entity_ids) {
        projections.insert(
            entity_id,
            lock_entity_projection(transaction, entity_id).await?,
        );
    }
    Ok(projections)
}

pub(crate) async fn affected_claims_for_source(
    transaction: &Transaction<'_>,
    source_entity_id: EntityId,
) -> Result<BTreeSet<ClaimId>, EntityRegistryError> {
    transaction
        .query(
            "SELECT claim_id
             FROM engram.claims
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND (subject_entity_id = $1 OR object_entity_id = $1)
             ORDER BY claim_id",
            &[&entity_uuid(source_entity_id)],
        )
        .await
        .map_err(map_db_error)?
        .iter()
        .map(|row| {
            row.try_get::<_, Uuid>(0)
                .map_err(|_| EntityRegistryError::InvalidStoredState)
                .and_then(core_claim_id)
        })
        .collect()
}

pub(crate) async fn insert_merge_lineage(
    transaction: &Transaction<'_>,
    merge: &EntityMerge,
    tenant_id: Uuid,
    purpose_scope: &[String],
) -> Result<(), EntityRegistryError> {
    let merge_id = merge_uuid(merge.merge_id());
    for evidence_segment_id in merge.evidence_segment_ids() {
        transaction
            .execute(
                "INSERT INTO engram.entity_merge_evidence_segments (
                    tenant_id, site_id, merge_id, evidence_segment_id,
                    purpose_scope
                ) VALUES ($1, $2, $3, $4, $5)",
                &[
                    &tenant_id,
                    &site_uuid(merge.site_id()),
                    &merge_id,
                    &Uuid::from_bytes(evidence_segment_id.into_bytes()),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    for claim_id in merge.affected_claim_ids() {
        transaction
            .execute(
                "INSERT INTO engram.entity_merge_affected_claims (
                    tenant_id, site_id, merge_id, claim_id, purpose_scope
                ) VALUES ($1, $2, $3, $4, $5)",
                &[
                    &tenant_id,
                    &site_uuid(merge.site_id()),
                    &merge_id,
                    &Uuid::from_bytes(claim_id.into_bytes()),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

pub(crate) async fn insert_split_lineage(
    transaction: &Transaction<'_>,
    split: &EntitySplit,
    tenant_id: Uuid,
    purpose_scope: &[String],
) -> Result<(), EntityRegistryError> {
    let split_id = Uuid::from_bytes(split.split_id().into_bytes());
    let source_entity_id = entity_uuid(split.source_entity_id());
    for target_entity_id in split.target_entity_ids() {
        transaction
            .execute(
                "INSERT INTO engram.entity_split_targets (
                    tenant_id, site_id, split_id, source_entity_id,
                    target_entity_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6)",
                &[
                    &tenant_id,
                    &site_uuid(split.site_id()),
                    &split_id,
                    &source_entity_id,
                    &entity_uuid(*target_entity_id),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    for evidence_segment_id in split.evidence_segment_ids() {
        transaction
            .execute(
                "INSERT INTO engram.entity_split_evidence_segments (
                    tenant_id, site_id, split_id, evidence_segment_id,
                    purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5)",
                &[
                    &tenant_id,
                    &site_uuid(split.site_id()),
                    &split_id,
                    &Uuid::from_bytes(evidence_segment_id.into_bytes()),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    for claim_id in split.affected_claim_ids() {
        transaction
            .execute(
                "INSERT INTO engram.entity_split_affected_claims (
                    tenant_id, site_id, split_id, claim_id, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5)",
                &[
                    &tenant_id,
                    &site_uuid(split.site_id()),
                    &split_id,
                    &Uuid::from_bytes(claim_id.into_bytes()),
                    &purpose_scope,
                ],
            )
            .await
            .map_err(map_db_error)?;
    }
    Ok(())
}

pub(crate) async fn scope_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
) -> Result<(), EntityRegistryError> {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .map_err(map_db_error)?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[
                &context.tenant_id.to_string(),
                &context.site_id.to_string(),
                &context.actor_id.to_string(),
                &context.purpose,
            ],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

fn entity_from_row(row: &Row) -> Result<Entity, EntityRegistryError> {
    let entity_id = uuid_from_row(row, 0).and_then(core_entity_id)?;
    let site_id = uuid_from_row(row, 1).and_then(core_site_id)?;
    let entity_type = row
        .try_get::<_, String>(2)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|value| parse_entity_type(&value))?;
    let status = row
        .try_get::<_, String>(3)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
        .and_then(|value| {
            EntityStatus::try_from(value.as_str())
                .map_err(|_| EntityRegistryError::InvalidStoredState)
        })?;
    let merge_target = row
        .try_get::<_, Option<Uuid>>(4)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .map(core_entity_id)
        .transpose()?;
    let privacy_scope = row
        .try_get::<_, Vec<String>>(5)
        .map_err(|_| EntityRegistryError::InvalidStoredState)?
        .into_iter()
        .map(|value| ScopeValue::new(value).map_err(|_| EntityRegistryError::InvalidStoredState))
        .collect::<Result<Vec<_>, _>>()
        .and_then(|values| {
            PrivacyScope::new(values).map_err(|_| EntityRegistryError::InvalidStoredState)
        })?;
    Entity::new(
        entity_id,
        site_id,
        entity_type,
        status,
        merge_target,
        privacy_scope,
    )
    .map_err(|_| EntityRegistryError::InvalidStoredState)
}

fn parse_entity_type(value: &str) -> Result<EntityType, EntityRegistryError> {
    EntityType::try_from(value).or(match value {
        "person" => Ok(EntityType::Person),
        "robot" => Ok(EntityType::Robot),
        "object_instance" => Ok(EntityType::ObjectInstance),
        "place" => Ok(EntityType::Place),
        "container" => Ok(EntityType::Container),
        "device" => Ok(EntityType::Device),
        "task" => Ok(EntityType::Task),
        "skill" => Ok(EntityType::Skill),
        "procedure" => Ok(EntityType::Procedure),
        "policy" => Ok(EntityType::Policy),
        "organization" => Ok(EntityType::Organization),
        "site" => Ok(EntityType::Site),
        "external_system" => Ok(EntityType::ExternalSystem),
        _ => Err(EntityRegistryError::InvalidStoredState),
    })
}

fn scope_strings(scope: &PrivacyScope) -> Vec<String> {
    scope
        .values()
        .map(|value| value.as_str().to_owned())
        .collect()
}

pub(crate) fn entity_uuid(value: EntityId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(crate) fn event_uuid(value: EventId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(crate) fn hypothesis_uuid(value: HypothesisId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(crate) fn merge_uuid(value: MergeId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn core_merge_id(value: Uuid) -> Result<MergeId, EntityRegistryError> {
    MergeId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn site_uuid(value: SiteId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(crate) fn core_entity_id(value: Uuid) -> Result<EntityId, EntityRegistryError> {
    EntityId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_site_id(value: Uuid) -> Result<SiteId, EntityRegistryError> {
    SiteId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_event_id(value: Uuid) -> Result<EventId, EntityRegistryError> {
    EventId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_actor_id(value: Uuid) -> Result<ActorId, EntityRegistryError> {
    ActorId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_hypothesis_id(value: Uuid) -> Result<HypothesisId, EntityRegistryError> {
    HypothesisId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_evidence_segment_id(
    value: Uuid,
) -> Result<EvidenceSegmentId, EntityRegistryError> {
    EvidenceSegmentId::from_bytes(*value.as_bytes())
        .map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn core_claim_id(value: Uuid) -> Result<ClaimId, EntityRegistryError> {
    ClaimId::from_bytes(*value.as_bytes()).map_err(|_| EntityRegistryError::InvalidStoredState)
}

fn uuid_from_row(row: &Row, index: usize) -> Result<Uuid, EntityRegistryError> {
    row.try_get(index)
        .map_err(|_| EntityRegistryError::InvalidStoredState)
}

pub(crate) fn local_database_config(database_url: &str) -> Result<Config, EntityRegistryError> {
    let config = Config::from_str(database_url).map_err(|_| EntityRegistryError::Database)?;
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => hostname
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback()),
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    let addresses_are_local = config.get_hostaddrs().iter().all(IpAddr::is_loopback);
    if !hosts_are_local || !addresses_are_local {
        return Err(EntityRegistryError::LocalDatabaseRequired);
    }
    Ok(config)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "map_err requires ownership while diagnostics remain deliberately redacted"
)]
pub(crate) fn map_db_error(error: tokio_postgres::Error) -> EntityRegistryError {
    match error.code() {
        Some(&SqlState::UNIQUE_VIOLATION) => EntityRegistryError::Conflict,
        Some(
            &SqlState::FOREIGN_KEY_VIOLATION
            | &SqlState::CHECK_VIOLATION
            | &SqlState::NOT_NULL_VIOLATION,
        ) => EntityRegistryError::InvalidRequest,
        _ => EntityRegistryError::Database,
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "map_err requires ownership while diagnostics remain deliberately redacted"
)]
fn map_split_db_error(error: tokio_postgres::Error) -> EntityRegistryError {
    if error
        .as_db_error()
        .and_then(|database| database.constraint())
        == Some("entity_splits_one_compensation")
    {
        EntityRegistryError::AlreadyCompensated
    } else {
        map_db_error(error)
    }
}

/// Append an alias under the caller's already authenticated transaction context.
/// The caller owns commit/rollback and must not expose a partial Entity effect.
pub(crate) async fn add_alias_in_transaction(
    transaction: &Transaction<'_>,
    context: &EntityRegistryContext,
    alias: &EntityAlias,
    validity: AliasValidity,
) -> Result<(), EntityRegistryError> {
    if site_uuid(alias.site_id()) != context.site_id {
        return Err(EntityRegistryError::InvalidRequest);
    }
    let alias_scope = scope_strings(alias.scope());
    if alias_scope.as_slice() != [context.purpose.as_str()] {
        return Err(EntityRegistryError::InvalidRequest);
    }
    require_visible_ids(
        transaction,
        ScopedParent::Entity,
        &BTreeSet::from([entity_uuid(alias.entity_id())]),
    )
    .await?;
    require_visible_ids(
        transaction,
        ScopedParent::Event,
        &BTreeSet::from([event_uuid(alias.source_event_id())]),
    )
    .await?;
    transaction
        .execute(
            "INSERT INTO engram.entity_aliases (
                    alias_id, tenant_id, site_id, entity_id, alias_kind,
                    alias_value, valid_time, source_event_id, version,
                    purpose_scope
                 ) VALUES (
                    $1, $2, $3, $4, $5, $6, tstzrange($7, $8, '[)'),
                    $9, $10, $11
                 )",
            &[
                &Uuid::from_bytes(alias.alias_id().into_bytes()),
                &context.tenant_id,
                &site_uuid(alias.site_id()),
                &entity_uuid(alias.entity_id()),
                &alias.kind().as_str(),
                &alias.value(),
                &validity.valid_from,
                &validity.valid_until,
                &event_uuid(alias.source_event_id()),
                &i32::try_from(alias.version()).map_err(|_| EntityRegistryError::InvalidRequest)?,
                &alias_scope,
            ],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        compensation_entity_ids, local_database_config, ordered_entity_ids, parse_entity_type,
        same_hypothesis, validate_policy_binding, validate_recorded_policy_binding, AliasValidity,
        EntityRegistryError, ScopedParent,
    };
    use chrono::{TimeZone, Utc};
    use engram_core::entity::{
        ActorId, EntityId, EntityType, EventId, EvidenceSegmentId, HypothesisId, IdentityCandidate,
        IdentityCandidateProbability, IdentityHypothesis, IdentityHypothesisStatus, MergePolicy,
        ProbabilityTolerance,
    };

    fn entity_id(last_byte: u8) -> EntityId {
        let mut bytes = [0_u8; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = last_byte;
        EntityId::from_bytes(bytes).expect("UUIDv7 Entity ID")
    }

    #[test]
    fn hypothesis_retry_compares_every_field_and_ignores_only_set_order() {
        let original = retry_hypothesis(0, false);
        assert!(same_hypothesis(&original, &retry_hypothesis(0, true)));
        for changed in 1..=8 {
            assert!(
                !same_hypothesis(&original, &retry_hypothesis(changed, false)),
                "changed field {changed} must conflict"
            );
        }
    }

    fn retry_hypothesis(changed: u8, reverse: bool) -> IdentityHypothesis {
        let bytes = |original, field| {
            entity_id(if changed != 0 && changed == field {
                99
            } else {
                original
            })
            .into_bytes()
        };
        let known_probability = if changed == 7 { 0.7 } else { 0.6 };
        let mut candidates = vec![
            IdentityCandidateProbability::new(
                IdentityCandidate::Known(entity_id(3)),
                known_probability,
            )
            .unwrap(),
            IdentityCandidateProbability::new(
                IdentityCandidate::NewEntity,
                1.0 - known_probability,
            )
            .unwrap(),
        ];
        let mut evidence = vec![
            EvidenceSegmentId::from_bytes(bytes(5, 8)).unwrap(),
            EvidenceSegmentId::from_bytes(bytes(6, 0)).unwrap(),
        ];
        if reverse {
            candidates.reverse();
            evidence.reverse();
        }
        IdentityHypothesis::new(
            HypothesisId::from_bytes(bytes(1, 1)).unwrap(),
            EventId::from_bytes(bytes(7, 2)).unwrap(),
            EntityId::from_bytes(bytes(2, 3)).unwrap(),
            ActorId::from_bytes(bytes(4, 4)).unwrap(),
            if changed == 5 {
                IdentityHypothesisStatus::Rejected
            } else {
                IdentityHypothesisStatus::Unresolved
            },
            candidates,
            evidence,
            ProbabilityTolerance::new(if changed == 6 { 0.000_000_5 } else { 0.000_001 }).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn rehydration_accepts_only_canonical_or_exact_legacy_entity_types() {
        assert_eq!(
            parse_entity_type("OBJECT_INSTANCE"),
            Ok(EntityType::ObjectInstance)
        );
        assert_eq!(
            parse_entity_type("object_instance"),
            Ok(EntityType::ObjectInstance)
        );
        assert!(parse_entity_type("Object_Instance").is_err());
        assert!(parse_entity_type("future_type").is_err());
    }

    #[test]
    fn local_candidate_accepts_only_explicit_loopback_or_unix_socket_hosts() {
        assert!(local_database_config("postgresql://127.0.0.1/engram").is_ok());
        assert!(local_database_config("postgresql://[::1]/engram").is_ok());
        #[cfg(unix)]
        assert!(local_database_config("host=/tmp dbname=engram").is_ok());

        assert!(local_database_config("postgresql://localhost/engram").is_err());
        assert!(local_database_config("dbname=engram").is_err());
        assert!(local_database_config("postgresql://127.0.0.1.evil/engram").is_err());
        assert!(local_database_config("postgresql://10.0.0.8/engram").is_err());
        assert!(
            local_database_config("host=example.invalid hostaddr=127.0.0.1 dbname=engram").is_err()
        );
        assert!(local_database_config("host=127.0.0.1 hostaddr=10.0.0.8 dbname=engram").is_err());
        assert!(local_database_config("host=127.0.0.1,10.0.0.8 dbname=engram").is_err());
    }

    #[test]
    fn sql_parameters_cast_through_builtin_driver_types() {
        let source = include_str!("postgres.rs");
        let entity_status_cast = ["::text::engram.", "entity_status"].concat();
        let uuid_text_cast = ["::uuid::", "text"].concat();

        assert_eq!(source.matches(&entity_status_cast).count(), 4);
        assert_eq!(source.matches(&uuid_text_cast).count(), 2);
        for parameter in 1..=7 {
            assert!(!source.contains(&format!("${parameter}::engram.entity_status")));
        }
    }

    #[test]
    fn every_parent_preflight_query_is_explicitly_rls_scoped() {
        for parent in [
            ScopedParent::Actor,
            ScopedParent::Claim,
            ScopedParent::Entity,
            ScopedParent::Event,
            ScopedParent::EvidenceSegment,
            ScopedParent::Site,
        ] {
            let query = parent.query();
            assert!(query.contains("engram.current_tenant_id()"));
            assert!(query.contains("engram.current_site_id()"));
        }
        assert!(ScopedParent::Site.query().contains("FROM engram.sites"));
    }

    #[test]
    fn entity_projection_lock_order_is_unique_and_uuid_sorted() {
        let first = entity_id(1);
        let last = entity_id(255);

        assert_eq!(ordered_entity_ids([last, first, last]), vec![first, last]);
    }

    #[test]
    fn compensation_lock_set_includes_source_and_every_target() {
        let source = entity_id(127);
        let first_target = entity_id(1);
        let last_target = entity_id(255);

        assert_eq!(
            compensation_entity_ids(source, [last_target, first_target]),
            vec![first_target, source, last_target]
        );
    }

    #[test]
    fn policy_binding_requires_exact_recorded_active_and_bound_snapshots() {
        let tolerance = ProbabilityTolerance::new(0.000_001).expect("tolerance");
        let recorded = MergePolicy::new(0.9, tolerance).expect("policy");
        let changed = MergePolicy::new(0.8, tolerance).expect("changed policy");

        assert_eq!(
            validate_policy_binding(
                recorded,
                recorded,
                recorded,
                EntityRegistryError::InvalidRequest,
            ),
            Ok(())
        );
        assert_eq!(
            validate_policy_binding(
                recorded,
                changed,
                recorded,
                EntityRegistryError::InvalidRequest,
            ),
            Err(EntityRegistryError::Conflict)
        );
        assert_eq!(
            validate_policy_binding(
                recorded,
                recorded,
                changed,
                EntityRegistryError::InvalidRequest,
            ),
            Err(EntityRegistryError::InvalidRequest)
        );
        assert_eq!(
            validate_policy_binding(
                recorded,
                recorded,
                changed,
                EntityRegistryError::InvalidStoredState,
            ),
            Err(EntityRegistryError::InvalidStoredState)
        );
    }

    #[test]
    fn historical_merge_policy_binding_ignores_later_active_policy() {
        let tolerance = ProbabilityTolerance::new(0.000_001).expect("tolerance");
        let recorded = MergePolicy::new(0.9, tolerance).expect("recorded policy");
        let later_active = MergePolicy::new(0.8, tolerance).expect("later policy");

        assert_eq!(
            validate_policy_binding(
                recorded,
                later_active,
                recorded,
                EntityRegistryError::InvalidRequest,
            ),
            Err(EntityRegistryError::Conflict)
        );
        assert_eq!(
            validate_recorded_policy_binding(
                recorded,
                recorded,
                EntityRegistryError::InvalidStoredState,
            ),
            Ok(())
        );
    }

    #[test]
    fn alias_validity_is_half_open_and_nonempty() {
        let start = Utc.timestamp_opt(10, 0).single().expect("time");
        let end = Utc.timestamp_opt(11, 0).single().expect("time");
        assert!(AliasValidity::new(start, None).is_ok());
        assert!(AliasValidity::new(start, Some(end)).is_ok());
        assert!(AliasValidity::new(start, Some(start)).is_err());
    }
}
