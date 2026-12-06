//! `PostgreSQL` adapter for one exact, scoped Belief projection transaction.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Debug, Formatter};

use engram_core::claim::{Claim, ClaimScope, ExactTimestamp, ScalarValue};
use engram_core::claim_edge::{ClaimEvidenceRelation, ClaimRelation, EdgeId};
use engram_core::entity::{ClaimId, EntityId};
use engram_hub::claims::{
    canonical_claim_from_row, canonical_v1_lineage_from_row, scope_claim_transaction,
    CanonicalV1LineageEntry, ClaimStoreContext, ClaimStoreError, CANONICAL_CLAIM_SELECT_COLUMNS,
    CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use engram_state::belief::{
    starter_projection_artifact_receipt, ExactBeliefValue, StarterBeliefSnapshot,
    StarterBeliefStatus,
};
use engram_state::starter::{
    project_beliefs, BoundValidatorResult, StarterProjection, StarterProjectionRequest,
    ValidationTarget,
};
use serde_json::{json, Value as JsonValue};
use sha2::{Digest, Sha256};
use tokio_postgres::{error::SqlState, Client, IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::{
    correction::{
        CommittedCorrection, CorrectionProjectionBackend, CorrectionProjectionExpectation,
    },
    ProjectKeyOutcome, ProjectKeyRequest, ProjectKeyStatus, ProjectionError, ProjectionRepository,
    MAX_BOUND_VALIDATOR_RESULTS, MAX_CLAIMS_PER_KEY, MAX_LINEAGE_EDGES_PER_KEY,
    MAX_STABLE_BELIEF_KEY_BYTES,
};

const LOCK_SUBJECT_SQL: &str = "SELECT entity_id
     FROM engram.entities
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND entity_id = $1
       AND status <> 'MERGED'
     FOR UPDATE NOWAIT";

/// Repeat the initial attempt at most three times for transaction conflicts.
const MAX_PROJECTION_ATTEMPTS: usize = 4;
/// Exact `bounded_canonical_byte_values` count cap in migration `0015`.
const MAX_PERSISTED_ALTERNATIVE_VALUES: usize = 64;
/// Exact canonical revision byte cap in migration `0015`.
const MAX_PERSISTED_CANONICAL_BYTES: usize = 4 * 1_024 * 1_024;
/// Exact canonical replay-input byte cap in migration `0015`.
const MAX_PERSISTED_PROJECTION_INPUT_BYTES: usize = 4 * 1_024 * 1_024;
/// Exact per-value and aggregate alternative byte caps in migration `0015`.
const MAX_PERSISTED_VALUE_BYTES: usize = 1_024 * 1_024;
const MAX_PERSISTED_ALTERNATIVE_BYTES: usize = 4 * 1_024 * 1_024;

type ProjectionAttemptResult<T> = Result<T, ProjectionAttemptError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProjectionAttemptError {
    Terminal(ProjectionError),
    RetryableDatabaseConflict,
}

impl From<ProjectionError> for ProjectionAttemptError {
    fn from(error: ProjectionError) -> Self {
        Self::Terminal(error)
    }
}

impl ProjectionAttemptError {
    const fn into_public(self) -> ProjectionError {
        match self {
            Self::Terminal(error) => error,
            Self::RetryableDatabaseConflict => ProjectionError::Conflict,
        }
    }
}

const SELECT_CURRENT_SQL: &str = "SELECT belief_id, latest_belief_history_id,
        projection_revision, projection_output_sha256,
        evaluated_at_seconds, evaluated_at_nanos
     FROM engram.beliefs_current
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND belief_contract_version = 1
       AND stable_belief_key_sha256 = $1
       AND stable_belief_key_bytes = $2
     FOR UPDATE";

const CORRECTION_CURRENT_POSTCONDITION_SQL: &str = "SELECT EXISTS (
    SELECT 1
    FROM engram.beliefs_current AS current_belief
    JOIN engram.belief_current_claims AS current_claim
      ON current_claim.tenant_id = current_belief.tenant_id
     AND current_claim.site_id = current_belief.site_id
     AND current_claim.belief_id = current_belief.belief_id
     AND current_claim.belief_history_id = current_belief.latest_belief_history_id
     AND current_claim.projection_revision = current_belief.projection_revision
     AND current_claim.belief_contract_version = 1
     AND current_claim.purpose_scope = current_belief.purpose_scope
     AND current_claim.claim_id = $6
     AND current_claim.relationship = 'SUPPORTS'::engram.claim_edge_kind
    JOIN engram.belief_current_claim_edges AS current_edge
      ON current_edge.tenant_id = current_belief.tenant_id
     AND current_edge.site_id = current_belief.site_id
     AND current_edge.belief_id = current_belief.belief_id
     AND current_edge.belief_history_id = current_belief.latest_belief_history_id
     AND current_edge.projection_revision = current_belief.projection_revision
     AND current_edge.belief_contract_version = 1
     AND current_edge.purpose_scope = current_belief.purpose_scope
     AND current_edge.edge_id = $7
    JOIN engram.claims AS correcting_claim
      ON correcting_claim.tenant_id = current_belief.tenant_id
     AND correcting_claim.site_id = current_belief.site_id
     AND correcting_claim.claim_id = current_claim.claim_id
     AND correcting_claim.claim_contract_version = 1
     AND correcting_claim.purpose_scope = current_belief.purpose_scope
     AND correcting_claim.value_kind = 'ENTITY'::engram.claim_value_kind
     AND correcting_claim.object_entity_id = $11
     AND correcting_claim.value_protobuf = $9
     AND correcting_claim.value_sha256 = $10
    JOIN engram.claim_edges AS correction_edge
      ON correction_edge.tenant_id = current_belief.tenant_id
     AND correction_edge.site_id = current_belief.site_id
     AND correction_edge.edge_id = current_edge.edge_id
     AND correction_edge.claim_edge_contract_version = 1
     AND correction_edge.from_claim_id = $6
     AND correction_edge.to_claim_id = $8
     AND correction_edge.edge_kind = 'CORRECTS'::engram.claim_edge_kind
     AND correction_edge.purpose_scope = current_belief.purpose_scope
    WHERE current_belief.tenant_id = engram.current_tenant_id()
      AND current_belief.site_id = engram.current_site_id()
      AND current_belief.belief_contract_version = 1
      AND current_belief.belief_id = $1
      AND current_belief.latest_belief_history_id = $2
      AND current_belief.projection_revision = $3
      AND current_belief.stable_belief_key_bytes = $4
      AND current_belief.stable_belief_key_sha256 = $5
      AND current_belief.selected_value_protobuf = $9
      AND current_belief.selected_value_sha256 = $10
      AND current_belief.status NOT IN ('UNKNOWN', 'DISPUTED')
      AND current_belief.predicate = 'owned_by'
      AND current_belief.projection_profile = 'OWNED_BY_V1'
      AND current_belief.evaluated_at_seconds = $12
      AND current_belief.evaluated_at_nanos = $13
      AND current_belief.purpose_scope = ARRAY[$14::text]
)";

const PROJECTION_CLOCK_SQL: &str = "SELECT
        floor(extract(epoch FROM exact_clock))::bigint,
        ((extract(epoch FROM exact_clock)
            - floor(extract(epoch FROM exact_clock))) * 1000000000)::integer
     FROM (SELECT clock_timestamp() AS exact_clock) AS projection_clock";

const INSERT_HISTORY_SQL: &str = "INSERT INTO engram.belief_history (
        belief_id, tenant_id, site_id, snapshot, projection_version,
        purpose_scope, belief_contract_version, stable_belief_key_bytes,
        stable_belief_key_sha256, selected_value, alternative_values,
        selected_value_protobuf, selected_value_sha256,
        alternative_value_protobufs, alternative_value_sha256s,
        probability, status, canonical_v1_bytes, canonical_v1_sha256,
        projection_input_v1_bytes, projection_input_sha256,
        projection_output_sha256,
        projection_revision, projection_artifact_name,
        projection_artifact_sha256, adjudicator_version,
        adjudicator_artifact_name, adjudicator_artifact_sha256,
        valid_time, valid_from_seconds, valid_from_nanos,
        valid_until_seconds, valid_until_nanos, scope_time,
        scope_valid_from_seconds, scope_valid_from_nanos,
        scope_valid_until_seconds, scope_valid_until_nanos,
        evaluated_at_seconds, evaluated_at_nanos,
        computed_at, computed_at_seconds, computed_at_nanos,
        expected_supporting_claim_count, expected_contradicting_claim_count,
        expected_unresolved_claim_count, expected_claim_edge_count,
        expected_validator_snapshot_count, lineage_manifest_sha256,
        replay_input_claim_count, replay_input_edge_count,
        replay_input_validator_count, subject_entity_id, predicate,
        organization_scope_id, household_scope_id, user_scope_id,
        robot_scope_id, task_scope_id, visibility_groups, privacy_class,
        projection_profile
     ) VALUES (
        $1, $2, $3, $4, $5, ARRAY[$6::text], 1, $7, $8, $9, $10,
        $11, $12, $13, $14, $15, $16::text::engram.belief_status,
        $17, $18, $19, $20, $18, $21, $22, $23, $24, $25, $26,
        tstzrange(
            engram.protobuf_timestamp_projection($27, $28),
            CASE WHEN $29::bigint IS NULL THEN NULL
                 ELSE engram.protobuf_timestamp_upper_projection($29, $30) END,
            '[)'
        ),
        $27, $28, $29, $30,
        CASE WHEN $31::bigint IS NULL THEN NULL ELSE tstzrange(
            engram.protobuf_timestamp_projection($31, $32),
            CASE WHEN $33::bigint IS NULL THEN NULL
                 ELSE engram.protobuf_timestamp_upper_projection($33, $34) END,
            '[)'
        ) END,
        $31, $32, $33, $34,
        $35, $36,
        engram.protobuf_timestamp_projection($37, $38), $37, $38,
        $39, $40, $41, $42, $43, $44, $45, $46, $47, $48, $49,
        $50, $51, $52, $53, $54, $55, $56::text::engram.privacy_class, $57
     ) RETURNING belief_history_id";

const INSERT_REPLAY_CLAIM_SQL: &str = "INSERT INTO engram.belief_history_replay_claims (
        tenant_id, site_id, belief_history_id, belief_id,
        projection_revision, belief_contract_version, claim_id,
        claim_contract_version, purpose_scope
     ) VALUES ($1, $2, $3, $4, $5, 1, $6, 1, ARRAY[$7::text])";

const INSERT_REPLAY_EDGE_SQL: &str = "INSERT INTO engram.belief_history_replay_claim_edges (
        tenant_id, site_id, belief_history_id, belief_id,
        projection_revision, belief_contract_version, edge_id,
        claim_edge_contract_version, purpose_scope
     ) VALUES ($1, $2, $3, $4, $5, 1, $6, 1, ARRAY[$7::text])";

const INSERT_REPLAY_VALIDATOR_SQL: &str = "INSERT INTO engram.belief_history_replay_validators (
        tenant_id, site_id, belief_history_id, belief_id,
        projection_revision, belief_contract_version, validator_kind,
        validation_target_bytes, validation_target_sha256,
        validation_target_kind, target_claim_id, second_target_claim_id,
        relation_edge_id, evaluated_at_seconds, evaluated_at_nanos,
        validator_contract_version, validator_version, verdict, reason_codes,
        canonical_result_bytes, canonical_result_sha256,
        validator_input_sha256, purpose_scope
     ) VALUES ($1, $2, $3, $4, $5, 1, $6, $7, $8, $9, $10, $11, $12,
        $13, $14, $15, $16, $17, $18, $19, $20, $21, ARRAY[$22::text])";

const INSERT_CURRENT_SQL: &str = "INSERT INTO engram.beliefs_current (
        belief_id, tenant_id, site_id, subject_entity_id, predicate,
        selected_value, alternative_values, probability, status, valid_time,
        computed_at, projection_version, adjudicator_version,
        independent_evidence_count, organization_scope_id,
        household_scope_id, user_scope_id, robot_scope_id, task_scope_id,
        purpose_scope, scope_time, privacy_class, actionability_summary,
        belief_contract_version, stable_belief_key_bytes,
        stable_belief_key_sha256, selected_value_protobuf,
        selected_value_sha256, alternative_value_protobufs,
        alternative_value_sha256s, canonical_v1_bytes, canonical_v1_sha256,
        projection_input_sha256, projection_output_sha256,
        projection_revision, latest_belief_history_id,
        projection_artifact_name, projection_artifact_sha256,
        adjudicator_artifact_name, adjudicator_artifact_sha256,
        valid_from_seconds, valid_from_nanos, valid_until_seconds,
        valid_until_nanos, scope_valid_from_seconds, scope_valid_from_nanos,
        scope_valid_until_seconds, scope_valid_until_nanos,
        evaluated_at_seconds, evaluated_at_nanos,
        computed_at_seconds, computed_at_nanos,
        expected_supporting_claim_count, expected_contradicting_claim_count,
        expected_unresolved_claim_count, expected_claim_edge_count,
        expected_validator_snapshot_count, lineage_manifest_sha256,
        visibility_groups, projection_profile
     ) SELECT
        $1, $2, $3, history.subject_entity_id, history.predicate,
        history.selected_value, history.alternative_values,
        history.probability, history.status, history.valid_time,
        history.computed_at, history.projection_version,
        history.adjudicator_version, 0,
        history.organization_scope_id, history.household_scope_id,
        history.user_scope_id, history.robot_scope_id, history.task_scope_id,
        history.purpose_scope, history.scope_time,
        history.privacy_class, '{}'::jsonb,
        1, history.stable_belief_key_bytes, history.stable_belief_key_sha256,
        history.selected_value_protobuf, history.selected_value_sha256,
        history.alternative_value_protobufs, history.alternative_value_sha256s,
        history.canonical_v1_bytes, history.canonical_v1_sha256,
        history.projection_input_sha256, history.projection_output_sha256,
        history.projection_revision, history.belief_history_id,
        history.projection_artifact_name, history.projection_artifact_sha256,
        history.adjudicator_artifact_name, history.adjudicator_artifact_sha256,
        history.valid_from_seconds, history.valid_from_nanos,
        history.valid_until_seconds, history.valid_until_nanos,
        history.scope_valid_from_seconds, history.scope_valid_from_nanos,
        history.scope_valid_until_seconds, history.scope_valid_until_nanos,
        history.evaluated_at_seconds, history.evaluated_at_nanos,
        history.computed_at_seconds, history.computed_at_nanos,
        history.expected_supporting_claim_count,
        history.expected_contradicting_claim_count,
        history.expected_unresolved_claim_count,
        history.expected_claim_edge_count,
        history.expected_validator_snapshot_count,
        history.lineage_manifest_sha256,
        history.visibility_groups,
        history.projection_profile
     FROM engram.belief_history AS history
     WHERE history.tenant_id = engram.current_tenant_id()
       AND history.site_id = engram.current_site_id()
       AND history.belief_history_id = $13
       AND history.subject_entity_id = $4
       AND history.predicate = $5
       AND history.organization_scope_id IS NOT DISTINCT FROM $6
       AND history.household_scope_id IS NOT DISTINCT FROM $7
       AND history.user_scope_id IS NOT DISTINCT FROM $8
       AND history.robot_scope_id IS NOT DISTINCT FROM $9
       AND history.task_scope_id IS NOT DISTINCT FROM $10
       AND history.purpose_scope = ARRAY[$11::text]
       AND history.privacy_class = $12::text::engram.privacy_class";

const UPDATE_CURRENT_SQL: &str = "UPDATE engram.beliefs_current AS current_belief
     SET selected_value = history.selected_value,
         alternative_values = history.alternative_values,
         probability = history.probability,
         status = history.status,
         valid_time = history.valid_time,
         computed_at = history.computed_at,
         projection_version = history.projection_version,
         adjudicator_version = history.adjudicator_version,
         independent_evidence_count = 0,
         scope_time = history.scope_time,
         visibility_groups = history.visibility_groups,
         actionability_summary = '{}'::jsonb,
         selected_value_protobuf = history.selected_value_protobuf,
         selected_value_sha256 = history.selected_value_sha256,
         alternative_value_protobufs = history.alternative_value_protobufs,
         alternative_value_sha256s = history.alternative_value_sha256s,
         canonical_v1_bytes = history.canonical_v1_bytes,
         canonical_v1_sha256 = history.canonical_v1_sha256,
         projection_input_sha256 = history.projection_input_sha256,
         projection_output_sha256 = history.projection_output_sha256,
         projection_revision = history.projection_revision,
         latest_belief_history_id = history.belief_history_id,
         projection_artifact_name = history.projection_artifact_name,
         projection_artifact_sha256 = history.projection_artifact_sha256,
         adjudicator_artifact_name = history.adjudicator_artifact_name,
         adjudicator_artifact_sha256 = history.adjudicator_artifact_sha256,
         valid_from_seconds = history.valid_from_seconds,
         valid_from_nanos = history.valid_from_nanos,
         valid_until_seconds = history.valid_until_seconds,
         valid_until_nanos = history.valid_until_nanos,
         scope_valid_from_seconds = history.scope_valid_from_seconds,
         scope_valid_from_nanos = history.scope_valid_from_nanos,
         scope_valid_until_seconds = history.scope_valid_until_seconds,
         scope_valid_until_nanos = history.scope_valid_until_nanos,
         evaluated_at_seconds = history.evaluated_at_seconds,
         evaluated_at_nanos = history.evaluated_at_nanos,
         computed_at_seconds = history.computed_at_seconds,
         computed_at_nanos = history.computed_at_nanos,
         expected_supporting_claim_count = history.expected_supporting_claim_count,
         expected_contradicting_claim_count = history.expected_contradicting_claim_count,
         expected_unresolved_claim_count = history.expected_unresolved_claim_count,
         expected_claim_edge_count = history.expected_claim_edge_count,
         expected_validator_snapshot_count = history.expected_validator_snapshot_count,
         lineage_manifest_sha256 = history.lineage_manifest_sha256
     FROM engram.belief_history AS history
     WHERE current_belief.tenant_id = engram.current_tenant_id()
       AND current_belief.site_id = engram.current_site_id()
       AND current_belief.belief_id = $1
       AND history.tenant_id = current_belief.tenant_id
       AND history.site_id = current_belief.site_id
       AND history.belief_history_id = $2";

/// Concrete adapter owning the full snapshot/load/adjudicate/persist transaction.
pub struct PostgresProjectionRepository {
    client: Client,
}

impl PostgresProjectionRepository {
    /// Retains a caller-authenticated `PostgreSQL` connection.
    #[must_use]
    pub const fn new(client: Client) -> Self {
        Self { client }
    }

    async fn project_key_inner(
        &mut self,
        request: ProjectKeyRequest,
        reconcile: bool,
    ) -> ProjectionAttemptResult<ProjectKeyOutcome> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::Serializable)
            .start()
            .await
            .map_err(map_database_attempt_error)?;
        let (context, mut target, validator_results) = request.into_parts();
        scope_and_lock_subject(&transaction, &context, target.subject()).await?;
        let claims = load_claims(
            &transaction,
            target.subject(),
            target.predicate().as_str(),
            target.scope(),
        )
        .await?;
        require_nonempty_claim_input(&claims)?;
        let (relations, evidence_relations) = load_lineage(&transaction, &claims).await?;
        if reconcile {
            let prior = transaction
                .query_opt(
                    SELECT_CURRENT_SQL,
                    &[
                        &target.key_hash().into_bytes().as_slice(),
                        &target.canonical_key_bytes(),
                    ],
                )
                .await
                .map_err(map_database_attempt_error)?;
            let mut time = claims
                .iter()
                .map(|c| c.recorded_at().timestamp())
                .chain(relations.iter().map(|r| r.recorded_at().timestamp()))
                .chain(
                    evidence_relations
                        .iter()
                        .map(|r| r.recorded_at().timestamp()),
                )
                .max()
                .ok_or(ProjectionError::NotFound)?;
            if let Some(row) = prior {
                let history = row_uuid(&row, 1)?;
                let count: i32 = transaction.query_one(
                    "SELECT replay_input_validator_count FROM engram.belief_history WHERE belief_history_id=$1 AND tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id()",
                    &[&history]).await.map_err(map_database_attempt_error)?.try_get(0).map_err(|_| ProjectionError::InvalidStoredState)?;
                if count != 0 {
                    // A validator batch is bound to the exact claim/edge input.
                    // Changed inputs must remain pending for a trusted caller.
                    require_archived_members(
                        &transaction,
                        history,
                        &claims,
                        &relations,
                        &evidence_relations,
                    )
                    .await?;
                    return Ok(ProjectKeyOutcome::new(
                        ProjectKeyStatus::Unchanged,
                        row_uuid(&row, 0)?,
                        history,
                        revision_from_row(&row, 2)?,
                        digest_from_row(&row, 3)?,
                    ));
                }
                time = time.max(exact_timestamp_from_row(&row, 4, 5)?);
            }
            target = engram_state::starter::StarterProjectionTarget::new(
                target.subject(),
                target.predicate().clone(),
                target.scope().clone(),
                target.profile(),
                time,
            );
        }
        preflight_validators(&validator_results, &claims, &relations)?;
        let pure_request = StarterProjectionRequest::new(
            target,
            claims,
            relations,
            evidence_relations,
            validator_results,
        );
        let projection =
            project_beliefs(&pure_request).map_err(|_| ProjectionError::Adjudication)?;
        let outcome = persist_projection(&transaction, &pure_request, &projection).await?;
        transaction
            .commit()
            .await
            .map_err(map_database_attempt_error)?;
        Ok(outcome)
    }
}

impl PostgresProjectionRepository {
    /// Refreshes a worker-discovered key from committed inputs. Previously
    /// validated revisions require a fresh explicit validator batch.
    /// # Errors
    /// Returns the bounded projector's scoped storage or adjudication errors.
    pub async fn reconcile_claim(
        &mut self,
        context: &ClaimStoreContext,
        claim: &Claim,
    ) -> Result<Option<ProjectKeyOutcome>, ProjectionError> {
        use engram_state::starter::{StarterProfile as P, StarterProjectionTarget};
        let proposition = claim.proposition();
        let Some(profile) = [
            P::OwnedByV1,
            P::NormalLocationV1,
            P::ObservedAtV1,
            P::InsideV1,
            P::OnV1,
            P::InRoomV1,
            P::TraversableV1,
        ]
        .into_iter()
        .find(|p| p.predicate() == proposition.predicate().as_str()) else {
            return Ok(None);
        };
        let target = StarterProjectionTarget::new(
            proposition.subject(),
            proposition.predicate().clone(),
            claim.scope().clone(),
            profile,
            claim.recorded_at().timestamp(),
        );
        self.project_with_retry(
            ProjectKeyRequest::new(context.clone(), target, Vec::new())?,
            true,
        )
        .await
        .map(Some)
    }

    async fn project_with_retry(
        &mut self,
        request: ProjectKeyRequest,
        reconcile: bool,
    ) -> Result<ProjectKeyOutcome, ProjectionError> {
        for attempt in 0..MAX_PROJECTION_ATTEMPTS {
            match self.project_key_inner(request.clone(), reconcile).await {
                Ok(outcome) => return Ok(outcome),
                Err(error) if attempt_consumes_retry_budget(error, attempt) => {}
                Err(error) => return Err(error.into_public()),
            }
        }
        unreachable!("the final projection attempt always returns")
    }
}

async fn require_archived_members(
    tx: &Transaction<'_>,
    history: Uuid,
    claims: &[Claim],
    relations: &[ClaimRelation],
    evidence: &[ClaimEvidenceRelation],
) -> ProjectionAttemptResult<()> {
    let mut claim_ids = claims
        .iter()
        .map(|c| claim_uuid(c.claim_id()))
        .collect::<Vec<_>>();
    let mut edge_ids = relations
        .iter()
        .map(|e| edge_uuid(e.edge_id()))
        .chain(evidence.iter().map(|e| edge_uuid(e.edge_id())))
        .collect::<Vec<_>>();
    claim_ids.sort_unstable();
    edge_ids.sort_unstable();
    let row = tx.query_one("SELECT
        ARRAY(SELECT claim_id FROM engram.belief_history_replay_claims WHERE belief_history_id=$1 AND tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() ORDER BY claim_id)=$2::uuid[] AND
        ARRAY(SELECT edge_id FROM engram.belief_history_replay_claim_edges WHERE belief_history_id=$1 AND tenant_id=engram.current_tenant_id() AND site_id=engram.current_site_id() ORDER BY edge_id)=$3::uuid[]",
        &[&history,&claim_ids,&edge_ids]).await.map_err(map_database_attempt_error)?;
    if row
        .try_get(0)
        .map_err(|_| ProjectionError::InvalidStoredState)?
    {
        Ok(())
    } else {
        Err(ProjectionError::IneligibleValidatorInput.into())
    }
}

impl ProjectionRepository for PostgresProjectionRepository {
    async fn project_key(
        &mut self,
        request: ProjectKeyRequest,
    ) -> Result<ProjectKeyOutcome, ProjectionError> {
        self.project_with_retry(request, false).await
    }
}

impl CorrectionProjectionBackend for PostgresProjectionRepository {
    async fn load_committed_correction(
        &mut self,
        context: &ClaimStoreContext,
        target: &engram_state::starter::StarterProjectionTarget,
        expectation: CorrectionProjectionExpectation,
    ) -> Result<CommittedCorrection, ProjectionError> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| ProjectionError::Database)?;
        scope_claim_transaction(&transaction, context)
            .await
            .map_err(map_claim_store_error)?;
        let sql = committed_correction_sql();
        let row = transaction
            .query_opt(
                &sql,
                &[
                    &claim_uuid(expectation.new_claim_id()),
                    &edge_uuid(expectation.corrects_edge_id()),
                    &claim_uuid(expectation.target_claim_id()),
                    &context.purpose(),
                ],
            )
            .await
            .map_err(|_| ProjectionError::Database)?
            .ok_or(ProjectionError::NotFound)?;
        transaction
            .commit()
            .await
            .map_err(|_| ProjectionError::Database)?;

        let claim = canonical_claim_from_row(&row).map_err(map_claim_store_error)?;
        if claim.claim_id() != expectation.new_claim_id()
            || claim.proposition().subject() != target.subject()
            || claim.proposition().predicate() != target.predicate()
            || claim.scope() != target.scope()
            || claim.valid_time() != expectation.corrected_valid_time()
        {
            return Err(ProjectionError::InvalidStoredState);
        }
        let corrected_owner = match claim.proposition().value() {
            ScalarValue::Entity(owner) => *owner,
            _ => return Err(ProjectionError::InvalidStoredState),
        };
        let corrected_value_protobuf = claim.proposition().value().draft_protobuf_bytes();
        let corrected_value_sha256 = claim.proposition().value().sha256().into_bytes();
        Ok(CommittedCorrection::new(
            expectation,
            corrected_owner,
            corrected_value_protobuf,
            corrected_value_sha256,
        ))
    }

    async fn observe_current_correction(
        &mut self,
        context: &ClaimStoreContext,
        target: &engram_state::starter::StarterProjectionTarget,
        outcome: &ProjectKeyOutcome,
        committed: &CommittedCorrection,
    ) -> Result<bool, ProjectionError> {
        let transaction = self
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| ProjectionError::Database)?;
        scope_claim_transaction(&transaction, context)
            .await
            .map_err(map_claim_store_error)?;
        let revision = i64::try_from(outcome.projection_revision())
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        let key_bytes = target.canonical_key_bytes();
        let key_sha256 = target.key_hash().into_bytes().to_vec();
        let value_sha256 = committed.corrected_value_sha256().to_vec();
        let evaluated_at_seconds = target.evaluated_at().seconds();
        let evaluated_at_nanos = i32::try_from(target.evaluated_at().nanos())
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        let expectation = committed.expectation();
        let row = transaction
            .query_one(
                CORRECTION_CURRENT_POSTCONDITION_SQL,
                &[
                    &outcome.belief_id(),
                    &outcome.belief_history_id(),
                    &revision,
                    &key_bytes,
                    &key_sha256,
                    &claim_uuid(expectation.new_claim_id()),
                    &edge_uuid(expectation.corrects_edge_id()),
                    &claim_uuid(expectation.target_claim_id()),
                    &committed.corrected_value_protobuf(),
                    &value_sha256,
                    &entity_uuid(committed.corrected_owner()),
                    &evaluated_at_seconds,
                    &evaluated_at_nanos,
                    &context.purpose(),
                ],
            )
            .await
            .map_err(|_| ProjectionError::Database)?;
        let observed = row
            .try_get::<_, bool>(0)
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        transaction
            .commit()
            .await
            .map_err(|_| ProjectionError::Database)?;
        Ok(observed)
    }
}

fn committed_correction_sql() -> String {
    format!(
        "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}
         FROM engram.claims AS correcting_claim
         WHERE correcting_claim.tenant_id = engram.current_tenant_id()
           AND correcting_claim.site_id = engram.current_site_id()
           AND correcting_claim.claim_contract_version = 1
           AND correcting_claim.claim_id = $1
           AND correcting_claim.purpose_scope = ARRAY[$4::text]
           AND EXISTS (
                SELECT 1
                FROM engram.claim_edges AS correction_edge
                WHERE correction_edge.tenant_id = correcting_claim.tenant_id
                  AND correction_edge.site_id = correcting_claim.site_id
                  AND correction_edge.claim_edge_contract_version = 1
                  AND correction_edge.edge_id = $2
                  AND correction_edge.from_claim_id = correcting_claim.claim_id
                  AND correction_edge.to_claim_id = $3
                  AND correction_edge.edge_kind = 'CORRECTS'::engram.claim_edge_kind
                  AND correction_edge.purpose_scope = correcting_claim.purpose_scope
           )"
    )
}

impl Debug for PostgresProjectionRepository {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PostgresProjectionRepository")
            .field("client", &"[REDACTED]")
            .finish()
    }
}

fn postgres_setting_literal(value: &str) -> String {
    let mut literal = String::with_capacity(value.len() + 3);
    literal.push_str("E'");
    for character in value.chars() {
        match character {
            '\'' => literal.push_str("''"),
            '\\' => literal.push_str("\\\\"),
            _ => literal.push(character),
        }
    }
    literal.push('\'');
    literal
}

async fn scope_and_lock_subject(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
    subject: EntityId,
) -> ProjectionAttemptResult<()> {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .map_err(map_database_attempt_error)?;
    let settings = format!(
        "SET LOCAL engram.tenant_id TO {};
         SET LOCAL engram.site_id TO {};
         SET LOCAL engram.actor_id TO {};
         SET LOCAL engram.purpose TO {}",
        postgres_setting_literal(&context.tenant_id().to_string()),
        postgres_setting_literal(&context.site_id().to_string()),
        postgres_setting_literal(&context.actor_id().to_string()),
        postgres_setting_literal(context.purpose()),
    );
    transaction
        .batch_execute(&settings)
        .await
        .map_err(map_database_attempt_error)?;
    transaction
        .query_opt(LOCK_SUBJECT_SQL, &[&entity_uuid(subject)])
        .await
        .map_err(map_database_attempt_error)?
        .ok_or(ProjectionError::NotFound)?;
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn load_claims(
    transaction: &Transaction<'_>,
    subject: EntityId,
    predicate: &str,
    scope: &ClaimScope,
) -> ProjectionAttemptResult<Vec<Claim>> {
    require_generic_projection_visibility(transaction).await?;
    let dimensions = scope.dimensions();
    let organization_id = dimensions.organization_id().map(scope_uuid);
    let household_id = dimensions.household_id().map(scope_uuid);
    let user_id = dimensions.user_id().map(scope_uuid);
    let robot_id = dimensions.robot_id().map(scope_uuid);
    let task_id = dimensions.task_id().map(scope_uuid);
    let (scope_from_seconds, scope_from_nanos, scope_until_seconds, scope_until_nanos) = scope
        .valid_time()
        .map_or((None, None, None, None), |interval| {
            (
                Some(interval.start().seconds()),
                Some(i32::try_from(interval.start().nanos()).expect("Protobuf nanos fit i32")),
                interval.end().map(ExactTimestamp::seconds),
                interval
                    .end()
                    .map(|end| i32::try_from(end.nanos()).expect("Protobuf nanos fit i32")),
            )
        });
    let visibility_groups = scope
        .visibility_groups()
        .map(|value| value.as_str().to_owned())
        .collect::<Vec<_>>();
    let fetch_limit = i64::try_from(MAX_CLAIMS_PER_KEY + 1).expect("bounded Claim limit fits i64");
    let sql = claim_load_sql();
    let rows = transaction
        .query(
            &sql,
            &[
                &entity_uuid(subject),
                &predicate,
                &organization_id,
                &household_id,
                &user_id,
                &robot_id,
                &task_id,
                &scope.purpose().as_str(),
                &scope_from_seconds,
                &scope_from_nanos,
                &scope_until_seconds,
                &scope_until_nanos,
                &visibility_groups,
                &scope.privacy().as_str(),
                &fetch_limit,
            ],
        )
        .await
        .map_err(map_database_attempt_error)?;
    if rows.len() > MAX_CLAIMS_PER_KEY {
        return Err(ProjectionError::InputLimitExceeded.into());
    }
    let parent_visibility = rows
        .iter()
        .map(|row| {
            row.try_get::<_, bool>("claim_parents_visible")
                .map_err(|_| ProjectionError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    require_complete_parent_visibility(parent_visibility)?;
    if let Some(row) = rows.first() {
        require_generic_projection_sources(transaction, row.get("claim_id")).await?;
    }
    Ok(rows
        .iter()
        .map(canonical_claim_from_row)
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_claim_store_error)?)
}

pub(crate) async fn require_generic_projection_sources(
    transaction: &Transaction<'_>,
    claim_id: Uuid,
) -> Result<(), ProjectionError> {
    transaction
        .execute(
            "SELECT engram.require_generic_projection_sources($1)",
            &[&claim_id],
        )
        .await
        .map(|_| ())
        .map_err(|error| source_origin_error(&error))
}

pub(crate) async fn require_generic_projection_visibility(
    transaction: &Transaction<'_>,
) -> Result<(), ProjectionError> {
    transaction
        .execute("SELECT engram.require_generic_projection_visibility()", &[])
        .await
        .map(|_| ())
        .map_err(|error| source_origin_error(&error))
}

fn source_origin_error(error: &tokio_postgres::Error) -> ProjectionError {
    match error.code().map(tokio_postgres::error::SqlState::code) {
        Some("P7501") => ProjectionError::SourceQualificationRequired,
        Some("P7502") => ProjectionError::AmbiguousHomewalkSource,
        Some("P7503") => ProjectionError::NotFound,
        Some("P7504") => ProjectionError::InputLimitExceeded,
        _ => ProjectionError::Database,
    }
}

async fn load_lineage(
    transaction: &Transaction<'_>,
    claims: &[Claim],
) -> ProjectionAttemptResult<(Vec<ClaimRelation>, Vec<ClaimEvidenceRelation>)> {
    if claims.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let claim_ids = claims
        .iter()
        .map(|claim| claim_uuid(claim.claim_id()))
        .collect::<Vec<_>>();
    let fetch_limit =
        i64::try_from(MAX_LINEAGE_EDGES_PER_KEY + 1).expect("bounded lineage limit fits i64");
    let rows = transaction
        .query(&lineage_load_sql(), &[&claim_ids, &fetch_limit])
        .await
        .map_err(map_database_attempt_error)?;
    if rows.len() > MAX_LINEAGE_EDGES_PER_KEY {
        return Err(ProjectionError::InputLimitExceeded.into());
    }
    let parent_visibility = rows
        .iter()
        .map(|row| {
            row.try_get::<_, bool>("lineage_parents_visible")
                .map_err(|_| ProjectionError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    require_complete_parent_visibility(parent_visibility)?;
    let mut relations = Vec::new();
    let mut evidence = Vec::new();
    for row in &rows {
        match canonical_v1_lineage_from_row(row).map_err(map_claim_store_error)? {
            CanonicalV1LineageEntry::Claim(relation) => relations.push(relation),
            CanonicalV1LineageEntry::Evidence(relation) => evidence.push(relation),
        }
    }
    Ok((relations, evidence))
}

fn require_nonempty_claim_input(claims: &[Claim]) -> Result<(), ProjectionError> {
    if claims.is_empty() {
        Err(ProjectionError::NotFound)
    } else {
        Ok(())
    }
}

fn preflight_validators(
    validators: &[BoundValidatorResult],
    claims: &[Claim],
    relations: &[ClaimRelation],
) -> Result<(), ProjectionError> {
    let claim_ids = claims.iter().map(Claim::claim_id).collect::<BTreeSet<_>>();
    let relation_endpoints = relations
        .iter()
        .map(|relation| {
            let mut endpoints = [relation.source_claim_id(), relation.target_claim_id()];
            endpoints.sort_unstable();
            (relation.edge_id(), endpoints)
        })
        .collect::<BTreeMap<_, _>>();
    for validator in validators {
        let target = validator.target();
        if target
            .claim_id()
            .is_some_and(|claim_id| !claim_ids.contains(&claim_id))
        {
            return Err(ProjectionError::IneligibleValidatorInput);
        }
        if let Some((first, second)) = target.claim_pair_ids() {
            if !claim_ids.contains(&first) || !claim_ids.contains(&second) {
                return Err(ProjectionError::IneligibleValidatorInput);
            }
            if let Some(edge_id) = target.relation_edge_id() {
                if relation_endpoints.get(&edge_id) != Some(&[first, second]) {
                    return Err(ProjectionError::IneligibleValidatorInput);
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_lines)]
async fn persist_projection(
    transaction: &Transaction<'_>,
    request: &StarterProjectionRequest,
    projection: &StarterProjection,
) -> ProjectionAttemptResult<ProjectKeyOutcome> {
    preflight_persistence_representation(projection)?;
    if let Some(claim) = request.claims().first() {
        require_generic_projection_sources(transaction, claim_uuid(claim.claim_id())).await?;
    }
    let target = projection.target();
    let key_bytes = target.canonical_key_bytes();
    let key_sha256 = target.key_hash().into_bytes().to_vec();
    let output_sha256 = projection.projection_hash().into_bytes();
    let existing = transaction
        .query_opt(SELECT_CURRENT_SQL, &[&key_sha256, &key_bytes])
        .await
        .map_err(map_database_attempt_error)?;
    if let Some(row) = existing.as_ref() {
        preflight_current_evaluation_time(
            target.evaluated_at(),
            exact_timestamp_from_row(row, 4, 5)?,
        )?;
        let stored_output = digest_from_row(row, 3)?;
        if stored_output == output_sha256 {
            return Ok(ProjectKeyOutcome::new(
                ProjectKeyStatus::Unchanged,
                row_uuid(row, 0)?,
                row_uuid(row, 1)?,
                revision_from_row(row, 2)?,
                output_sha256,
            ));
        }
    }

    let (belief_id, projection_revision) = match existing.as_ref() {
        Some(row) => (
            row_uuid(row, 0)?,
            revision_from_row(row, 2)?
                .checked_add(1)
                .ok_or(ProjectionError::InvalidStoredState)?,
        ),
        None => (database_uuid_v7(transaction).await?, 1),
    };
    let snapshot = projection.current();
    let selected_value = snapshot.selected().map(exact_value_json).transpose()?;
    let alternative_values = JsonValue::Array(
        snapshot
            .alternatives()
            .iter()
            .map(exact_value_json)
            .collect::<Result<Vec<_>, _>>()?,
    );
    let selected_protobuf = snapshot
        .selected()
        .map(|value| value.canonical_bytes().to_vec());
    let selected_sha256 = snapshot
        .selected()
        .map(|value| value.sha256().into_bytes().to_vec());
    let alternative_protobufs = snapshot
        .alternatives()
        .iter()
        .map(|value| value.canonical_bytes().to_vec())
        .collect::<Vec<_>>();
    let alternative_sha256s = snapshot
        .alternatives()
        .iter()
        .map(|value| value.sha256().into_bytes().to_vec())
        .collect::<Vec<_>>();
    let status = status_name(snapshot.status());
    let snapshot_json = projection_snapshot_json(request, projection)?;
    let interval = snapshot.valid_time();
    let valid_from_seconds = interval.start().seconds();
    let valid_from_nanos =
        i32::try_from(interval.start().nanos()).map_err(|_| ProjectionError::InvalidStoredState)?;
    let valid_until_seconds = interval.end().map(ExactTimestamp::seconds);
    let valid_until_nanos = interval
        .end()
        .map(|end| i32::try_from(end.nanos()))
        .transpose()
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let scope_interval = target.scope().valid_time();
    let scope_from_seconds = scope_interval.map(|value| value.start().seconds());
    let scope_from_nanos = scope_interval
        .map(|value| i32::try_from(value.start().nanos()))
        .transpose()
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let scope_until_seconds = scope_interval
        .and_then(engram_core::claim::WorldValidInterval::end)
        .map(ExactTimestamp::seconds);
    let scope_until_nanos = scope_interval
        .and_then(engram_core::claim::WorldValidInterval::end)
        .map(|value| i32::try_from(value.nanos()))
        .transpose()
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let evaluated_at_seconds = target.evaluated_at().seconds();
    let evaluated_at_nanos = i32::try_from(target.evaluated_at().nanos())
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let clock = transaction
        .query_one(PROJECTION_CLOCK_SQL, &[])
        .await
        .map_err(map_database_attempt_error)?;
    let computed_at_seconds = clock
        .try_get::<_, i64>(0)
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let computed_at_nanos = clock
        .try_get::<_, i32>(1)
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let supporting_count = count_i32(snapshot.lineage().supporting_claim_ids().len())?;
    let contradicting_count = count_i32(snapshot.lineage().contradicting_claim_ids().len())?;
    let unresolved_count = count_i32(snapshot.lineage().unresolved_claim_ids().len())?;
    let edge_ids = snapshot_edge_ids(snapshot);
    let edge_count = count_i32(edge_ids.len())?;
    let consumed_validators = consumed_validators(snapshot, request.validator_results())?;
    let validator_count = count_i32(consumed_validators.len())?;
    let lineage_manifest = lineage_manifest(snapshot, &consumed_validators).to_vec();
    let replay_membership = CanonicalReplayMembership::new(request)?;
    let replay_counts = replay_membership.counts()?;
    let replay_input_claim_count = replay_counts.claims;
    let replay_input_edge_count = replay_counts.edges()?;
    let replay_input_validator_count = replay_counts.validator_results;
    let projection_artifact = starter_projection_artifact_receipt();
    let adjudicator_artifact = target.profile().adjudicator_artifact();
    let projection_canonical = projection.canonical_v1_bytes().to_vec();
    let projection_input_v1_bytes = projection.canonical_input_v1_bytes().to_vec();
    let projection_input_sha256 = projection.input_hash().into_bytes().to_vec();
    let output_sha256_vec = output_sha256.to_vec();
    let purpose = target.scope().purpose().as_str();
    let subject_entity_id = entity_uuid(target.subject());
    let predicate = target.predicate().as_str();
    let dimensions = target.scope().dimensions();
    let organization_scope_id = dimensions.organization_id().map(scope_uuid);
    let household_scope_id = dimensions.household_id().map(scope_uuid);
    let user_scope_id = dimensions.user_id().map(scope_uuid);
    let robot_scope_id = dimensions.robot_id().map(scope_uuid);
    let task_scope_id = dimensions.task_id().map(scope_uuid);
    let visibility_groups = target
        .scope()
        .visibility_groups()
        .map(|group| group.as_str().to_owned())
        .collect::<Vec<_>>();
    let privacy_class = target.scope().privacy().as_str();
    let projection_profile = target.profile().as_str();
    let revision_i64 =
        i64::try_from(projection_revision).map_err(|_| ProjectionError::InvalidStoredState)?;

    let history_row = transaction
        .query_one(
            INSERT_HISTORY_SQL,
            &[
                &belief_id,
                &scope_uuid(target.scope().tenant_id()),
                &site_uuid(target.scope().site_id()),
                &snapshot_json,
                &projection_artifact.version(),
                &purpose,
                &key_bytes,
                &key_sha256,
                &selected_value,
                &alternative_values,
                &selected_protobuf,
                &selected_sha256,
                &alternative_protobufs,
                &alternative_sha256s,
                &snapshot.probability().get(),
                &status,
                &projection_canonical,
                &output_sha256_vec,
                &projection_input_v1_bytes,
                &projection_input_sha256,
                &revision_i64,
                &projection_artifact.name(),
                &projection_artifact.content_hash().as_bytes().as_slice(),
                &adjudicator_artifact.version(),
                &adjudicator_artifact.name(),
                &adjudicator_artifact.content_hash().as_bytes().as_slice(),
                &valid_from_seconds,
                &valid_from_nanos,
                &valid_until_seconds,
                &valid_until_nanos,
                &scope_from_seconds,
                &scope_from_nanos,
                &scope_until_seconds,
                &scope_until_nanos,
                &evaluated_at_seconds,
                &evaluated_at_nanos,
                &computed_at_seconds,
                &computed_at_nanos,
                &supporting_count,
                &contradicting_count,
                &unresolved_count,
                &edge_count,
                &validator_count,
                &lineage_manifest,
                &replay_input_claim_count,
                &replay_input_edge_count,
                &replay_input_validator_count,
                &subject_entity_id,
                &predicate,
                &organization_scope_id,
                &household_scope_id,
                &user_scope_id,
                &robot_scope_id,
                &task_scope_id,
                &visibility_groups,
                &privacy_class,
                &projection_profile,
            ],
        )
        .await
        .map_err(map_database_attempt_error)?;
    let history_id = row_uuid(&history_row, 0)?;

    insert_replay_membership(
        transaction,
        target,
        belief_id,
        history_id,
        projection_revision,
        &replay_membership,
    )
    .await?;

    insert_history_lineage(
        transaction,
        target,
        belief_id,
        history_id,
        projection_revision,
        snapshot,
        &edge_ids,
        &consumed_validators,
    )
    .await?;

    if existing.is_some() {
        let updated = transaction
            .execute(UPDATE_CURRENT_SQL, &[&belief_id, &history_id])
            .await
            .map_err(map_database_attempt_error)?;
        if updated != 1 {
            return Err(ProjectionError::Conflict.into());
        }
    } else {
        let inserted = transaction
            .execute(
                INSERT_CURRENT_SQL,
                &[
                    &belief_id,
                    &scope_uuid(target.scope().tenant_id()),
                    &site_uuid(target.scope().site_id()),
                    &subject_entity_id,
                    &predicate,
                    &organization_scope_id,
                    &household_scope_id,
                    &user_scope_id,
                    &robot_scope_id,
                    &task_scope_id,
                    &purpose,
                    &privacy_class,
                    &history_id,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
        if inserted != 1 {
            return Err(ProjectionError::Conflict.into());
        }
    }
    replace_current_lineage(
        transaction,
        target,
        belief_id,
        history_id,
        projection_revision,
        snapshot,
        &edge_ids,
    )
    .await?;

    Ok(ProjectKeyOutcome::new(
        ProjectKeyStatus::Changed,
        belief_id,
        history_id,
        projection_revision,
        output_sha256,
    ))
}

async fn insert_replay_membership(
    transaction: &Transaction<'_>,
    target: &engram_state::starter::StarterProjectionTarget,
    belief_id: Uuid,
    history_id: Uuid,
    revision: u64,
    membership: &CanonicalReplayMembership<'_>,
) -> ProjectionAttemptResult<()> {
    let tenant_id = scope_uuid(target.scope().tenant_id());
    let site_id = site_uuid(target.scope().site_id());
    let revision = i64::try_from(revision).map_err(|_| ProjectionError::InvalidStoredState)?;
    let purpose = target.scope().purpose().as_str();

    for claim in membership.claims.values() {
        transaction
            .execute(
                INSERT_REPLAY_CLAIM_SQL,
                &[
                    &tenant_id,
                    &site_id,
                    &history_id,
                    &belief_id,
                    &revision,
                    &claim_uuid(claim.claim_id()),
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    for edge_id in membership
        .claim_relations
        .keys()
        .chain(membership.evidence_relations.keys())
    {
        transaction
            .execute(
                INSERT_REPLAY_EDGE_SQL,
                &[
                    &tenant_id,
                    &site_id,
                    &history_id,
                    &belief_id,
                    &revision,
                    &edge_uuid(*edge_id),
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    for validator in membership.validator_results.values() {
        let evaluated_at_seconds = validator.evaluated_at().seconds();
        let evaluated_at_nanos = i32::try_from(validator.evaluated_at().nanos())
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        let result = validator.result();
        let validator_contract_version = i16::try_from(result.contract_version())
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        let (validation_target_kind, target_claim_id, second_target_claim_id, relation_edge_id) =
            replay_validator_target_columns(validator.target());
        let target_bytes = validator.target().canonical_bytes();
        let target_sha256 = validator.target().sha256().into_bytes().to_vec();
        let result_bytes = result.canonical_snapshot().into_bytes();
        let result_sha256 = Sha256::digest(&result_bytes).to_vec();
        let reason_codes = result
            .reason_codes()
            .iter()
            .map(|reason| reason.as_str().to_owned())
            .collect::<Vec<_>>();
        transaction
            .execute(
                INSERT_REPLAY_VALIDATOR_SQL,
                &[
                    &tenant_id,
                    &site_id,
                    &history_id,
                    &belief_id,
                    &revision,
                    &result.validator_kind().as_str(),
                    &target_bytes,
                    &target_sha256,
                    &validation_target_kind,
                    &target_claim_id,
                    &second_target_claim_id,
                    &relation_edge_id,
                    &evaluated_at_seconds,
                    &evaluated_at_nanos,
                    &validator_contract_version,
                    &result.validator_version(),
                    &result.verdict().as_str(),
                    &reason_codes,
                    &result_bytes,
                    &result_sha256,
                    &validator.input_hash().as_bytes().as_slice(),
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    Ok(())
}

fn preflight_persistence_representation(
    projection: &StarterProjection,
) -> Result<(), ProjectionError> {
    let key_bytes = projection.target().canonical_key_bytes();
    if key_bytes.is_empty()
        || key_bytes.len() > MAX_STABLE_BELIEF_KEY_BYTES
        || projection.canonical_v1_bytes().is_empty()
        || projection.canonical_v1_bytes().len() > MAX_PERSISTED_CANONICAL_BYTES
    {
        return Err(ProjectionError::InputLimitExceeded);
    }
    preflight_projection_input_length(projection.canonical_input_v1_bytes().len())?;
    let snapshot = projection.current();
    let alternative_lengths = snapshot
        .alternatives()
        .iter()
        .map(|value| value.canonical_bytes().len())
        .collect::<Vec<_>>();
    preflight_exact_value_lengths(
        snapshot
            .selected()
            .map(|value| value.canonical_bytes().len()),
        &alternative_lengths,
    )
}

fn preflight_projection_input_length(length: usize) -> Result<(), ProjectionError> {
    if length == 0 || length > MAX_PERSISTED_PROJECTION_INPUT_BYTES {
        Err(ProjectionError::InputLimitExceeded)
    } else {
        Ok(())
    }
}

fn preflight_exact_value_lengths(
    selected_length: Option<usize>,
    alternative_lengths: &[usize],
) -> Result<(), ProjectionError> {
    let selected_exceeds_limit =
        selected_length.is_some_and(|length| length == 0 || length > MAX_PERSISTED_VALUE_BYTES);
    let alternatives_exceed_limit = alternative_lengths.len() > MAX_PERSISTED_ALTERNATIVE_VALUES
        || alternative_lengths
            .iter()
            .any(|length| *length == 0 || *length > MAX_PERSISTED_VALUE_BYTES);
    let alternative_total = alternative_lengths
        .iter()
        .try_fold(0_usize, |total, length| total.checked_add(*length));
    if selected_exceeds_limit
        || alternatives_exceed_limit
        || alternative_total.is_none_or(|total| total > MAX_PERSISTED_ALTERNATIVE_BYTES)
    {
        Err(ProjectionError::InputLimitExceeded)
    } else {
        Ok(())
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one immutable revision binds Claim, Edge, and validator lineage atomically"
)]
async fn insert_history_lineage(
    transaction: &Transaction<'_>,
    target: &engram_state::starter::StarterProjectionTarget,
    belief_id: Uuid,
    history_id: Uuid,
    revision: u64,
    snapshot: &StarterBeliefSnapshot,
    edge_ids: &BTreeSet<Uuid>,
    validators: &[&BoundValidatorResult],
) -> ProjectionAttemptResult<()> {
    let tenant_id = scope_uuid(target.scope().tenant_id());
    let site_id = site_uuid(target.scope().site_id());
    let revision = i64::try_from(revision).map_err(|_| ProjectionError::InvalidStoredState)?;
    let purpose = target.scope().purpose().as_str();
    for (relationship, claim_ids) in [
        ("SUPPORTS", snapshot.lineage().supporting_claim_ids()),
        ("CONTRADICTS", snapshot.lineage().contradicting_claim_ids()),
    ] {
        for claim_id in claim_ids {
            transaction
                .execute(
                    "INSERT INTO engram.belief_history_claims (
                        tenant_id, site_id, belief_history_id, claim_id,
                        relationship, purpose_scope, belief_contract_version,
                        belief_id, projection_revision
                     ) VALUES ($1, $2, $3, $4, $5::text::engram.claim_edge_kind,
                        ARRAY[$6::text], 1, $7, $8)",
                    &[
                        &tenant_id,
                        &site_id,
                        &history_id,
                        &claim_uuid(*claim_id),
                        &relationship,
                        &purpose,
                        &belief_id,
                        &revision,
                    ],
                )
                .await
                .map_err(map_database_attempt_error)?;
        }
    }
    for edge_id in edge_ids {
        transaction
            .execute(
                "INSERT INTO engram.belief_history_claim_edges (
                    tenant_id, site_id, belief_history_id, belief_id,
                    projection_revision, edge_id, belief_contract_version,
                    purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, 1, ARRAY[$7::text])",
                &[
                    &tenant_id,
                    &site_id,
                    &history_id,
                    &belief_id,
                    &revision,
                    edge_id,
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    for claim_id in snapshot.lineage().unresolved_claim_ids() {
        transaction
            .execute(
                "INSERT INTO engram.belief_history_unresolved_claims (
                    tenant_id, site_id, belief_id, belief_history_id,
                    projection_revision, claim_id, belief_contract_version,
                    purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, $6, 1, ARRAY[$7::text])",
                &[
                    &tenant_id,
                    &site_id,
                    &belief_id,
                    &history_id,
                    &revision,
                    &claim_uuid(*claim_id),
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    for validator in validators {
        let result = validator.result();
        let target_bytes = validator.target().canonical_bytes();
        let target_sha256 = validator.target().sha256().into_bytes().to_vec();
        let result_bytes = result.canonical_snapshot().into_bytes();
        let result_sha256 = Sha256::digest(&result_bytes).to_vec();
        let reason_codes = result
            .reason_codes()
            .iter()
            .map(|reason| reason.as_str().to_owned())
            .collect::<Vec<_>>();
        let validator_contract_version = i16::try_from(result.contract_version())
            .map_err(|_| ProjectionError::InvalidStoredState)?;
        transaction
            .execute(
                "INSERT INTO engram.belief_history_validator_snapshots (
                    tenant_id, site_id, belief_history_id, belief_id,
                    projection_revision, belief_contract_version,
                    validator_kind, validation_target_bytes,
                    validation_target_sha256, validator_contract_version,
                    validator_version, verdict, reason_codes,
                    canonical_result_bytes, canonical_result_sha256,
                    validator_input_sha256, purpose_scope
                 ) VALUES ($1, $2, $3, $4, $5, 1, $6, $7, $8, $9,
                    $10, $11, $12, $13, $14, $15, ARRAY[$16::text])",
                &[
                    &tenant_id,
                    &site_id,
                    &history_id,
                    &belief_id,
                    &revision,
                    &result.validator_kind().as_str(),
                    &target_bytes,
                    &target_sha256,
                    &validator_contract_version,
                    &result.validator_version(),
                    &result.verdict().as_str(),
                    &reason_codes,
                    &result_bytes,
                    &result_sha256,
                    &validator.input_hash().as_bytes().as_slice(),
                    &purpose,
                ],
            )
            .await
            .map_err(map_database_attempt_error)?;
    }
    Ok(())
}

async fn replace_current_lineage(
    transaction: &Transaction<'_>,
    target: &engram_state::starter::StarterProjectionTarget,
    belief_id: Uuid,
    history_id: Uuid,
    revision: u64,
    snapshot: &StarterBeliefSnapshot,
    edge_ids: &BTreeSet<Uuid>,
) -> ProjectionAttemptResult<()> {
    let writer = CurrentLineageWriter {
        transaction,
        tenant_id: scope_uuid(target.scope().tenant_id()),
        site_id: site_uuid(target.scope().site_id()),
        belief_id,
        history_id,
        revision: i64::try_from(revision).map_err(|_| ProjectionError::InvalidStoredState)?,
        purpose: target.scope().purpose().as_str(),
    };
    writer.clear().await?;
    writer.insert_claims(snapshot).await?;
    writer.insert_edges(edge_ids).await?;
    writer.insert_unresolved(snapshot).await
}

struct CurrentLineageWriter<'a, 'connection> {
    transaction: &'a Transaction<'connection>,
    tenant_id: Uuid,
    site_id: Uuid,
    belief_id: Uuid,
    history_id: Uuid,
    revision: i64,
    purpose: &'a str,
}

impl CurrentLineageWriter<'_, '_> {
    async fn clear(&self) -> ProjectionAttemptResult<()> {
        for table in [
            "belief_current_claims",
            "belief_current_unresolved_claims",
            "belief_current_claim_edges",
        ] {
            let statement = format!(
                "DELETE FROM engram.{table}
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND belief_id = $1"
            );
            self.transaction
                .execute(&statement, &[&self.belief_id])
                .await
                .map_err(map_database_attempt_error)?;
        }
        Ok(())
    }

    async fn insert_claims(&self, snapshot: &StarterBeliefSnapshot) -> ProjectionAttemptResult<()> {
        for (relationship, claim_ids) in [
            ("SUPPORTS", snapshot.lineage().supporting_claim_ids()),
            ("CONTRADICTS", snapshot.lineage().contradicting_claim_ids()),
        ] {
            for claim_id in claim_ids {
                self.transaction
                    .execute(
                        "INSERT INTO engram.belief_current_claims (
                            tenant_id, site_id, belief_id, claim_id, relationship,
                            purpose_scope, belief_contract_version,
                            belief_history_id, projection_revision
                         ) VALUES ($1, $2, $3, $4,
                            $5::text::engram.claim_edge_kind,
                            ARRAY[$6::text], 1, $7, $8)",
                        &[
                            &self.tenant_id,
                            &self.site_id,
                            &self.belief_id,
                            &claim_uuid(*claim_id),
                            &relationship,
                            &self.purpose,
                            &self.history_id,
                            &self.revision,
                        ],
                    )
                    .await
                    .map_err(map_database_attempt_error)?;
            }
        }
        Ok(())
    }

    async fn insert_edges(&self, edge_ids: &BTreeSet<Uuid>) -> ProjectionAttemptResult<()> {
        for edge_id in edge_ids {
            self.transaction
                .execute(
                    "INSERT INTO engram.belief_current_claim_edges (
                        tenant_id, site_id, belief_id, belief_history_id,
                        projection_revision, edge_id, belief_contract_version,
                        purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, 1, ARRAY[$7::text])",
                    &[
                        &self.tenant_id,
                        &self.site_id,
                        &self.belief_id,
                        &self.history_id,
                        &self.revision,
                        edge_id,
                        &self.purpose,
                    ],
                )
                .await
                .map_err(map_database_attempt_error)?;
        }
        Ok(())
    }

    async fn insert_unresolved(
        &self,
        snapshot: &StarterBeliefSnapshot,
    ) -> ProjectionAttemptResult<()> {
        for claim_id in snapshot.lineage().unresolved_claim_ids() {
            self.transaction
                .execute(
                    "INSERT INTO engram.belief_current_unresolved_claims (
                        tenant_id, site_id, belief_id, belief_history_id,
                        projection_revision, claim_id, belief_contract_version,
                        purpose_scope
                     ) VALUES ($1, $2, $3, $4, $5, $6, 1, ARRAY[$7::text])",
                    &[
                        &self.tenant_id,
                        &self.site_id,
                        &self.belief_id,
                        &self.history_id,
                        &self.revision,
                        &claim_uuid(*claim_id),
                        &self.purpose,
                    ],
                )
                .await
                .map_err(map_database_attempt_error)?;
        }
        Ok(())
    }
}

fn claim_load_sql() -> String {
    format!(
        "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, claim_parents_visible
         FROM (
            SELECT candidate.*,
                (
                    (candidate.object_entity_id IS NULL
                        OR visible_object.entity_id IS NOT NULL)
                    AND source_event.event_id IS NOT NULL
                    AND source_admission.event_id IS NOT NULL
                    AND proposer.actor_id IS NOT NULL
                ) AS claim_parents_visible
            FROM engram.claims AS candidate
            LEFT JOIN engram.entities AS visible_object
              ON visible_object.tenant_id = candidate.tenant_id
             AND visible_object.site_id = candidate.site_id
             AND visible_object.entity_id = candidate.object_entity_id
             AND visible_object.status <> 'MERGED'
            LEFT JOIN engram.events AS source_event
              ON source_event.tenant_id = candidate.tenant_id
             AND source_event.site_id = candidate.site_id
             AND source_event.event_id = candidate.source_event_id
            LEFT JOIN engram.event_admission_records AS source_admission
              ON source_admission.tenant_id = candidate.tenant_id
             AND source_admission.site_id = candidate.site_id
             AND source_admission.event_id = candidate.source_event_id
            LEFT JOIN engram.actors AS proposer
              ON proposer.tenant_id = candidate.tenant_id
             AND proposer.site_id = candidate.site_id
             AND proposer.actor_id = candidate.proposed_by_actor_id
            WHERE candidate.tenant_id = engram.current_tenant_id()
              AND candidate.site_id = engram.current_site_id()
              AND candidate.claim_contract_version = 1
              AND candidate.subject_entity_id = $1
              AND candidate.predicate = $2
              AND candidate.organization_scope_id IS NOT DISTINCT FROM $3
              AND candidate.household_scope_id IS NOT DISTINCT FROM $4
              AND candidate.user_scope_id IS NOT DISTINCT FROM $5
              AND candidate.robot_scope_id IS NOT DISTINCT FROM $6
              AND candidate.task_scope_id IS NOT DISTINCT FROM $7
              AND candidate.purpose_scope = ARRAY[$8::text]
              AND candidate.scope_valid_from_seconds IS NOT DISTINCT FROM $9
              AND candidate.scope_valid_from_nanos IS NOT DISTINCT FROM $10
              AND candidate.scope_valid_until_seconds IS NOT DISTINCT FROM $11
              AND candidate.scope_valid_until_nanos IS NOT DISTINCT FROM $12
              AND candidate.visibility_groups = $13
              AND candidate.privacy_class = $14::text::engram.privacy_class
            ORDER BY candidate.claim_id
            LIMIT $15
         ) AS bounded_claims
         ORDER BY claim_id"
    )
}

fn require_complete_parent_visibility(
    visibilities: impl IntoIterator<Item = bool>,
) -> Result<(), ProjectionError> {
    if visibilities.into_iter().all(|visible| visible) {
        Ok(())
    } else {
        Err(ProjectionError::NotFound)
    }
}

fn lineage_load_sql() -> String {
    format!(
        "SELECT {CANONICAL_V1_LINEAGE_SELECT_COLUMNS}, lineage_parents_visible
         FROM (
            SELECT edge.*,
                (
                    source_claim.claim_id IS NOT NULL
                    AND source_event.event_id IS NOT NULL
                    AND source_admission.event_id IS NOT NULL
                    AND proposer.actor_id IS NOT NULL
                    AND (
                        (
                            edge.to_claim_id IS NOT NULL
                            AND target_claim.claim_id IS NOT NULL
                        )
                        OR (
                            edge.to_claim_id IS NULL
                            AND edge.target_event_id IS NOT NULL
                            AND evidence_event.event_id IS NOT NULL
                            AND evidence_admission.event_id IS NOT NULL
                            AND evidence_reference.event_id IS NOT NULL
                        )
                    )
                ) AS lineage_parents_visible
            FROM engram.claim_edges AS edge
            LEFT JOIN engram.claims AS source_claim
              ON source_claim.tenant_id = edge.tenant_id
             AND source_claim.site_id = edge.site_id
             AND source_claim.claim_id = edge.from_claim_id
             AND source_claim.claim_contract_version = 1
            LEFT JOIN engram.claims AS target_claim
              ON target_claim.tenant_id = edge.tenant_id
             AND target_claim.site_id = edge.site_id
             AND target_claim.claim_id = edge.to_claim_id
             AND target_claim.claim_contract_version = 1
            LEFT JOIN engram.events AS source_event
              ON source_event.tenant_id = edge.tenant_id
             AND source_event.site_id = edge.site_id
             AND source_event.event_id = edge.source_event_id
            LEFT JOIN engram.event_admission_records AS source_admission
              ON source_admission.tenant_id = edge.tenant_id
             AND source_admission.site_id = edge.site_id
             AND source_admission.event_id = edge.source_event_id
            LEFT JOIN engram.actors AS proposer
              ON proposer.tenant_id = edge.tenant_id
             AND proposer.site_id = edge.site_id
             AND proposer.actor_id = edge.proposed_by_actor_id
            LEFT JOIN engram.events AS evidence_event
              ON evidence_event.tenant_id = edge.tenant_id
             AND evidence_event.site_id = edge.site_id
             AND evidence_event.event_id = edge.target_event_id
            LEFT JOIN engram.event_admission_records AS evidence_admission
              ON evidence_admission.tenant_id = edge.tenant_id
             AND evidence_admission.site_id = edge.site_id
             AND evidence_admission.event_id = edge.target_event_id
            LEFT JOIN engram.event_mcap_evidence_references AS evidence_reference
              ON evidence_reference.tenant_id = edge.tenant_id
             AND evidence_reference.site_id = edge.site_id
             AND evidence_reference.event_id = edge.target_event_id
             AND evidence_reference.reference_ordinal
                    = edge.target_evidence_reference_ordinal
            WHERE edge.tenant_id = engram.current_tenant_id()
              AND edge.site_id = engram.current_site_id()
              AND edge.claim_edge_contract_version = 1
              AND (
                    (
                        edge.to_claim_id IS NOT NULL
                        AND edge.from_claim_id = ANY($1::uuid[])
                        AND edge.to_claim_id = ANY($1::uuid[])
                    )
                    OR (
                        edge.to_claim_id IS NULL
                        AND edge.from_claim_id = ANY($1::uuid[])
                    )
              )
            ORDER BY edge.edge_id
            LIMIT $2
         ) AS bounded_lineage
         ORDER BY edge_id"
    )
}

fn consumed_validators<'a>(
    snapshot: &StarterBeliefSnapshot,
    validators: &'a [BoundValidatorResult],
) -> Result<Vec<&'a BoundValidatorResult>, ProjectionError> {
    let consumed = snapshot
        .lineage()
        .validations()
        .iter()
        .map(|lineage| lineage.canonical_binding().to_vec())
        .collect::<BTreeSet<_>>();
    let available = validators
        .iter()
        .map(|validator| (validator.canonical_binding(), validator))
        .collect::<BTreeMap<_, _>>();
    consumed
        .iter()
        .map(|binding| {
            available
                .get(binding)
                .copied()
                .ok_or(ProjectionError::InvalidStoredState)
        })
        .collect()
}

fn snapshot_edge_ids(snapshot: &StarterBeliefSnapshot) -> BTreeSet<Uuid> {
    snapshot
        .lineage()
        .claim_relations()
        .iter()
        .map(|edge| edge_uuid(edge.edge_id()))
        .chain(
            snapshot
                .lineage()
                .evidence_relations()
                .iter()
                .map(|edge| edge_uuid(edge.edge_id())),
        )
        .collect()
}

fn lineage_manifest(
    snapshot: &StarterBeliefSnapshot,
    validators: &[&BoundValidatorResult],
) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(b"engram.projection.lineage-manifest.v1\0");
    for claim_id in snapshot.lineage().supporting_claim_ids() {
        update_manifest(&mut digest, b"SUPPORT", claim_id.as_bytes());
    }
    for claim_id in snapshot.lineage().contradicting_claim_ids() {
        update_manifest(&mut digest, b"CONTRADICT", claim_id.as_bytes());
    }
    for claim_id in snapshot.lineage().unresolved_claim_ids() {
        update_manifest(&mut digest, b"UNRESOLVED", claim_id.as_bytes());
    }
    for edge_id in snapshot_edge_ids(snapshot) {
        update_manifest(&mut digest, b"EDGE", edge_id.as_bytes());
    }
    for validator in validators {
        update_manifest(&mut digest, b"VALIDATOR", &validator.canonical_binding());
    }
    digest.finalize().into()
}

fn update_manifest(digest: &mut Sha256, label: &[u8], value: &[u8]) {
    digest.update((label.len() as u64).to_be_bytes());
    digest.update(label);
    digest.update((value.len() as u64).to_be_bytes());
    digest.update(value);
}

fn exact_value_json(value: &ExactBeliefValue) -> Result<JsonValue, ProjectionError> {
    match value.value() {
        ScalarValue::Entity(entity_id) => Ok(json!({
            "entity_id": Uuid::from_bytes(entity_id.into_bytes())
        })),
        ScalarValue::Boolean(value) => Ok(json!({"boolean": value})),
        _ => Err(ProjectionError::InvalidStoredState),
    }
}

fn projection_snapshot_json(
    request: &StarterProjectionRequest,
    projection: &StarterProjection,
) -> Result<JsonValue, ProjectionError> {
    let target = projection.target();
    let projection_artifact = starter_projection_artifact_receipt();
    let adjudicator_artifact = target.profile().adjudicator_artifact();
    Ok(json!({
        "belief_contract_version": 1,
        "target": projection_target_json(target),
        "stable_belief_key_sha256": hex_bytes(target.key_hash().as_bytes()),
        "projection_input_sha256": hex_bytes(projection.input_hash().as_bytes()),
        "projection_output_sha256": hex_bytes(projection.projection_hash().as_bytes()),
        "replay_input_manifest": replay_input_manifest(request, projection)?,
        "projection_artifact": {
            "name": projection_artifact.name(),
            "version": projection_artifact.version(),
            "content_sha256": hex_bytes(projection_artifact.content_hash().as_bytes()),
        },
        "adjudicator_artifact": {
            "name": adjudicator_artifact.name(),
            "version": adjudicator_artifact.version(),
            "content_sha256": hex_bytes(adjudicator_artifact.content_hash().as_bytes()),
        },
        "current": belief_snapshot_json(projection.current())?,
        "history": projection.history()
            .iter()
            .map(belief_snapshot_json)
            .collect::<Result<Vec<_>, _>>()?,
    }))
}

fn replay_input_manifest(
    request: &StarterProjectionRequest,
    projection: &StarterProjection,
) -> Result<JsonValue, ProjectionError> {
    let projection_input_digest: [u8; 32] =
        Sha256::digest(projection.canonical_input_v1_bytes()).into();
    if request.target() != projection.target()
        || projection_input_digest != projection.input_hash().into_bytes()
    {
        return Err(ProjectionError::InvalidStoredState);
    }
    let membership = CanonicalReplayMembership::new(request)?;
    let counts = membership.counts()?;

    Ok(json!({
        "manifest_version": 1,
        "projection_input_sha256": hex_bytes(&projection_input_digest),
        "target": projection_target_json(projection.target()),
        "target_canonical_sha256":
            hex_bytes(projection.target().evaluation_target_hash().as_bytes()),
        "counts": {
            "claims": counts.claims,
            "claim_relations": counts.claim_relations,
            "evidence_relations": counts.evidence_relations,
            "validator_results": counts.validator_results,
        },
        "claims": membership.claims.values().map(|claim| json!({
            "claim_id": claim_uuid(claim.claim_id()),
            "append_sha256": hex_bytes(claim.append_fingerprint().as_bytes()),
            "recorded_at": timestamp_json(claim.recorded_at().timestamp()),
        })).collect::<Vec<_>>(),
        "claim_relations": membership.claim_relations.values().map(|relation| json!({
            "edge_id": edge_uuid(relation.edge_id()),
            "source_claim_id": claim_uuid(relation.source_claim_id()),
            "target_claim_id": claim_uuid(relation.target_claim_id()),
            "kind": relation.kind().as_str(),
            "append_sha256": hex_bytes(relation.append_fingerprint().as_bytes()),
            "recorded_at": timestamp_json(relation.recorded_at().timestamp()),
        })).collect::<Vec<_>>(),
        "evidence_relations": membership.evidence_relations.values().map(|relation| {
            let reference = relation.evidence_reference();
            json!({
                "edge_id": edge_uuid(relation.edge_id()),
                "claim_id": claim_uuid(relation.claim_id()),
                "event_id": Uuid::from_bytes(reference.event_id().into_bytes()),
                "reference_ordinal": reference.reference_ordinal(),
                "kind": relation.kind().as_str(),
                "append_sha256": hex_bytes(relation.append_fingerprint().as_bytes()),
                "recorded_at": timestamp_json(relation.recorded_at().timestamp()),
            })
        }).collect::<Vec<_>>(),
        "validator_results": membership.validator_results.values().map(|bound| {
            let target = bound.target();
            let result = bound.result();
            let canonical_binding = bound.canonical_binding();
            let canonical_result = result.canonical_snapshot();
            json!({
                "target": validation_target_json(target),
                "target_canonical_sha256": hex_bytes(target.sha256().as_bytes()),
                "evaluated_at": timestamp_json(bound.evaluated_at()),
                "validator_kind": result.validator_kind().as_str(),
                "validator_contract_version": result.contract_version(),
                "validator_version": result.validator_version(),
                "verdict": result.verdict().as_str(),
                "reason_codes": result.reason_codes().iter()
                    .map(|reason| reason.as_str()).collect::<Vec<_>>(),
                "canonical_binding_hex": hex_bytes(&canonical_binding),
                "canonical_binding_sha256": digest_hex(&canonical_binding),
                "canonical_result": canonical_result,
                "canonical_result_sha256": digest_hex(canonical_result.as_bytes()),
            })
        }).collect::<Vec<_>>(),
    }))
}

fn projection_target_json(target: &engram_state::starter::StarterProjectionTarget) -> JsonValue {
    let scope = target.scope();
    let dimensions = scope.dimensions();
    json!({
        "subject_entity_id": entity_uuid(target.subject()),
        "predicate": target.predicate().as_str(),
        "profile": target.profile().as_str(),
        "evaluated_at": timestamp_json(target.evaluated_at()),
        "scope": {
            "tenant_id": scope_uuid(scope.tenant_id()),
            "site_id": site_uuid(scope.site_id()),
            "organization_scope_id": dimensions.organization_id().map(scope_uuid),
            "household_scope_id": dimensions.household_id().map(scope_uuid),
            "user_scope_id": dimensions.user_id().map(scope_uuid),
            "robot_scope_id": dimensions.robot_id().map(scope_uuid),
            "task_scope_id": dimensions.task_id().map(scope_uuid),
            "purpose": scope.purpose().as_str(),
            "valid_time": scope.valid_time().map(interval_json),
            "visibility_groups": scope.visibility_groups()
                .map(engram_core::entity::ScopeValue::as_str)
                .collect::<Vec<_>>(),
            "privacy_class": scope.privacy().as_str(),
        },
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ReplayMembershipCounts {
    claims: i32,
    claim_relations: i32,
    evidence_relations: i32,
    validator_results: i32,
}

impl ReplayMembershipCounts {
    fn edges(self) -> Result<i32, ProjectionError> {
        self.claim_relations
            .checked_add(self.evidence_relations)
            .ok_or(ProjectionError::InputLimitExceeded)
    }
}

#[derive(Debug)]
struct CanonicalReplayMembership<'a> {
    claims: BTreeMap<ClaimId, &'a Claim>,
    claim_relations: BTreeMap<EdgeId, &'a ClaimRelation>,
    evidence_relations: BTreeMap<EdgeId, &'a ClaimEvidenceRelation>,
    validator_results: BTreeMap<Vec<u8>, &'a BoundValidatorResult>,
}

impl<'a> CanonicalReplayMembership<'a> {
    fn new(request: &'a StarterProjectionRequest) -> Result<Self, ProjectionError> {
        let claim_relations = canonical_archive_relations(request.relations())?;
        let evidence_relations = canonical_archive_evidence(request.evidence_relations())?;
        if claim_relations
            .keys()
            .any(|edge_id| evidence_relations.contains_key(edge_id))
        {
            return Err(ProjectionError::InvalidStoredState);
        }
        Ok(Self {
            claims: canonical_archive_claims(request.claims())?,
            claim_relations,
            evidence_relations,
            validator_results: canonical_archive_validators(request.validator_results())?,
        })
    }

    fn counts(&self) -> Result<ReplayMembershipCounts, ProjectionError> {
        let edge_count = self
            .claim_relations
            .len()
            .checked_add(self.evidence_relations.len())
            .ok_or(ProjectionError::InputLimitExceeded)?;
        if self.claims.len() > MAX_CLAIMS_PER_KEY
            || edge_count > MAX_LINEAGE_EDGES_PER_KEY
            || self.validator_results.len() > MAX_BOUND_VALIDATOR_RESULTS
        {
            return Err(ProjectionError::InputLimitExceeded);
        }
        Ok(ReplayMembershipCounts {
            claims: count_i32(self.claims.len())?,
            claim_relations: count_i32(self.claim_relations.len())?,
            evidence_relations: count_i32(self.evidence_relations.len())?,
            validator_results: count_i32(self.validator_results.len())?,
        })
    }
}

fn canonical_archive_claims(input: &[Claim]) -> Result<BTreeMap<ClaimId, &Claim>, ProjectionError> {
    let mut claims = BTreeMap::new();
    for claim in input {
        if let Some(previous) = claims.insert(claim.claim_id(), claim) {
            if previous.append_fingerprint() != claim.append_fingerprint()
                || previous.recorded_at() != claim.recorded_at()
            {
                return Err(ProjectionError::InvalidStoredState);
            }
        }
    }
    Ok(claims)
}

fn canonical_archive_relations(
    input: &[ClaimRelation],
) -> Result<BTreeMap<EdgeId, &ClaimRelation>, ProjectionError> {
    let mut relations = BTreeMap::new();
    for relation in input {
        if let Some(previous) = relations.insert(relation.edge_id(), relation) {
            if previous.append_fingerprint() != relation.append_fingerprint()
                || previous.recorded_at() != relation.recorded_at()
            {
                return Err(ProjectionError::InvalidStoredState);
            }
        }
    }
    Ok(relations)
}

fn canonical_archive_evidence(
    input: &[ClaimEvidenceRelation],
) -> Result<BTreeMap<EdgeId, &ClaimEvidenceRelation>, ProjectionError> {
    let mut evidence = BTreeMap::new();
    for relation in input {
        if let Some(previous) = evidence.insert(relation.edge_id(), relation) {
            if previous.append_fingerprint() != relation.append_fingerprint()
                || previous.recorded_at() != relation.recorded_at()
            {
                return Err(ProjectionError::InvalidStoredState);
            }
        }
    }
    Ok(evidence)
}

fn canonical_archive_validators(
    input: &[BoundValidatorResult],
) -> Result<BTreeMap<Vec<u8>, &BoundValidatorResult>, ProjectionError> {
    let mut validators = BTreeMap::new();
    for bound in input {
        let identity = validator_archive_identity(bound)?;
        if let Some(previous) = validators.insert(identity, bound) {
            if previous.canonical_binding() != bound.canonical_binding() {
                return Err(ProjectionError::InvalidStoredState);
            }
        }
    }
    Ok(validators)
}

/// Mirrors the validated state projector's private canonical validation identity.
fn validator_archive_identity(bound: &BoundValidatorResult) -> Result<Vec<u8>, ProjectionError> {
    let mut identity = Vec::new();
    archive_identity_field(
        &mut identity,
        bound.result().validator_kind().as_str().as_bytes(),
    )?;
    match bound.target() {
        ValidationTarget::Claim(claim_id) => {
            archive_identity_field(&mut identity, b"C")?;
            archive_identity_field(&mut identity, claim_id.as_bytes())?;
        }
        ValidationTarget::ClaimPair {
            first,
            second,
            relation_edge_id,
        } => {
            archive_identity_field(&mut identity, b"P")?;
            archive_identity_field(&mut identity, first.as_bytes())?;
            archive_identity_field(&mut identity, second.as_bytes())?;
            if let Some(edge_id) = relation_edge_id {
                identity.push(1);
                archive_identity_field(&mut identity, edge_id.as_bytes())?;
            } else {
                identity.push(0);
            }
        }
    }
    archive_identity_field(&mut identity, &bound.evaluated_at().seconds().to_be_bytes())?;
    archive_identity_field(&mut identity, &bound.evaluated_at().nanos().to_be_bytes())?;
    Ok(identity)
}

fn archive_identity_field(output: &mut Vec<u8>, value: &[u8]) -> Result<(), ProjectionError> {
    let length = u64::try_from(value.len()).map_err(|_| ProjectionError::InvalidStoredState)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

fn validation_target_json(target: ValidationTarget) -> JsonValue {
    match target {
        ValidationTarget::Claim(claim_id) => json!({
            "kind": "CLAIM",
            "claim_id": claim_uuid(claim_id),
        }),
        ValidationTarget::ClaimPair {
            first,
            second,
            relation_edge_id,
        } => json!({
            "kind": "CLAIM_PAIR",
            "first_claim_id": claim_uuid(first),
            "second_claim_id": claim_uuid(second),
            "relation_edge_id": relation_edge_id.map(edge_uuid),
        }),
    }
}

fn replay_validator_target_columns(
    target: ValidationTarget,
) -> (&'static str, Uuid, Option<Uuid>, Option<Uuid>) {
    match target {
        ValidationTarget::Claim(claim_id) => ("CLAIM", claim_uuid(claim_id), None, None),
        ValidationTarget::ClaimPair {
            first,
            second,
            relation_edge_id,
        } => (
            "CLAIM_PAIR",
            claim_uuid(first),
            Some(claim_uuid(second)),
            relation_edge_id.map(edge_uuid),
        ),
    }
}

fn digest_hex(value: &[u8]) -> String {
    let digest: [u8; 32] = Sha256::digest(value).into();
    hex_bytes(&digest)
}

fn belief_snapshot_json(snapshot: &StarterBeliefSnapshot) -> Result<JsonValue, ProjectionError> {
    let lineage = snapshot.lineage();
    Ok(json!({
        "selected_value": snapshot.selected().map(exact_value_json).transpose()?,
        "alternative_values": snapshot.alternatives()
            .iter()
            .map(exact_value_json)
            .collect::<Result<Vec<_>, _>>()?,
        "probability": snapshot.probability().get(),
        "status": status_name(snapshot.status()),
        "valid_time": belief_interval_json(snapshot.valid_time()),
        "projection_version": snapshot.projection_version(),
        "adjudicator_version": snapshot.adjudicator_version(),
        "lineage": {
            "supporting_claim_ids": lineage.supporting_claim_ids()
                .iter().copied().map(claim_uuid).collect::<Vec<_>>(),
            "contradicting_claim_ids": lineage.contradicting_claim_ids()
                .iter().copied().map(claim_uuid).collect::<Vec<_>>(),
            "unresolved_claim_ids": lineage.unresolved_claim_ids()
                .iter().copied().map(claim_uuid).collect::<Vec<_>>(),
            "claim_relations": lineage.claim_relations().iter().map(|edge| json!({
                "edge_id": edge_uuid(edge.edge_id()),
                "source_claim_id": claim_uuid(edge.source_claim_id()),
                "target_claim_id": claim_uuid(edge.target_claim_id()),
                "kind": edge.kind().as_str(),
                "append_sha256": hex_bytes(edge.append_fingerprint().as_bytes()),
                "recorded_at": timestamp_json(edge.recorded_at().timestamp()),
            })).collect::<Vec<_>>(),
            "evidence_relations": lineage.evidence_relations().iter().map(|edge| {
                let evidence = edge.evidence_reference();
                json!({
                    "edge_id": edge_uuid(edge.edge_id()),
                    "claim_id": claim_uuid(edge.claim_id()),
                    "event_id": Uuid::from_bytes(evidence.event_id().into_bytes()),
                    "reference_ordinal": evidence.reference_ordinal(),
                    "kind": edge.kind().as_str(),
                    "append_sha256": hex_bytes(edge.append_fingerprint().as_bytes()),
                    "recorded_at": timestamp_json(edge.recorded_at().timestamp()),
                })
            }).collect::<Vec<_>>(),
            "validator_results": lineage.validations().iter().map(|validation| json!({
                "canonical_binding_hex": hex_bytes(validation.canonical_binding()),
                "canonical_result": validation.canonical_result_snapshot(),
            })).collect::<Vec<_>>(),
        },
    }))
}

fn belief_interval_json(interval: engram_state::belief::BeliefInterval) -> JsonValue {
    json!({
        "start": timestamp_json(interval.start()),
        "end": interval.end().map(timestamp_json),
        "semantics": "[start,end)",
    })
}

fn interval_json(interval: engram_core::claim::WorldValidInterval) -> JsonValue {
    json!({
        "start": timestamp_json(interval.start()),
        "end": interval.end().map(timestamp_json),
        "semantics": "[start,end)",
    })
}

fn timestamp_json(timestamp: ExactTimestamp) -> JsonValue {
    json!({"seconds": timestamp.seconds(), "nanos": timestamp.nanos()})
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    output
}

const fn status_name(status: StarterBeliefStatus) -> &'static str {
    match status {
        StarterBeliefStatus::Unknown => "UNKNOWN",
        StarterBeliefStatus::Provisional => "PROVISIONAL",
        StarterBeliefStatus::Disputed => "DISPUTED",
    }
}

async fn database_uuid_v7(transaction: &Transaction<'_>) -> ProjectionAttemptResult<Uuid> {
    Ok(transaction
        .query_one("SELECT uuidv7()", &[])
        .await
        .map_err(map_database_attempt_error)?
        .try_get(0)
        .map_err(|_| ProjectionError::InvalidStoredState)?)
}

fn count_i32(value: usize) -> Result<i32, ProjectionError> {
    i32::try_from(value).map_err(|_| ProjectionError::InputLimitExceeded)
}

fn preflight_current_evaluation_time(
    requested: ExactTimestamp,
    stored: ExactTimestamp,
) -> Result<(), ProjectionError> {
    if requested < stored {
        Err(ProjectionError::Conflict)
    } else {
        Ok(())
    }
}

fn exact_timestamp_from_row(
    row: &Row,
    seconds_index: usize,
    nanos_index: usize,
) -> Result<ExactTimestamp, ProjectionError> {
    let seconds = row
        .try_get::<_, i64>(seconds_index)
        .map_err(|_| ProjectionError::InvalidStoredState)?;
    let nanos = row
        .try_get::<_, i32>(nanos_index)
        .map_err(|_| ProjectionError::InvalidStoredState)
        .and_then(|value| u32::try_from(value).map_err(|_| ProjectionError::InvalidStoredState))?;
    ExactTimestamp::new(seconds, nanos).map_err(|_| ProjectionError::InvalidStoredState)
}

fn revision_from_row(row: &Row, index: usize) -> Result<u64, ProjectionError> {
    row.try_get::<_, i64>(index)
        .map_err(|_| ProjectionError::InvalidStoredState)
        .and_then(|value| u64::try_from(value).map_err(|_| ProjectionError::InvalidStoredState))
}

fn row_uuid(row: &Row, index: usize) -> Result<Uuid, ProjectionError> {
    row.try_get(index)
        .map_err(|_| ProjectionError::InvalidStoredState)
}

fn digest_from_row(row: &Row, index: usize) -> Result<[u8; 32], ProjectionError> {
    row.try_get::<_, Vec<u8>>(index)
        .map_err(|_| ProjectionError::InvalidStoredState)?
        .try_into()
        .map_err(|_| ProjectionError::InvalidStoredState)
}

const fn entity_uuid(value: EntityId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

const fn claim_uuid(value: ClaimId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

const fn edge_uuid(value: EdgeId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

const fn scope_uuid(value: engram_core::claim::ScopeId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

const fn site_uuid(value: engram_core::entity::SiteId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn map_claim_store_error(error: ClaimStoreError) -> ProjectionError {
    match error {
        ClaimStoreError::InvalidContext
        | ClaimStoreError::LocalDatabaseRequired
        | ClaimStoreError::InvalidRequest => ProjectionError::InvalidRequest,
        ClaimStoreError::NotFound => ProjectionError::NotFound,
        ClaimStoreError::Conflict => ProjectionError::Conflict,
        ClaimStoreError::Database => ProjectionError::Database,
        ClaimStoreError::InvalidStoredState => ProjectionError::InvalidStoredState,
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "Result::map_err transfers the owned driver error into this redacting boundary"
)]
fn map_database_attempt_error(error: tokio_postgres::Error) -> ProjectionAttemptError {
    if is_retryable_database_error(&error) {
        ProjectionAttemptError::RetryableDatabaseConflict
    } else {
        ProjectionError::Database.into()
    }
}

fn is_retryable_database_error(error: &tokio_postgres::Error) -> bool {
    is_retryable_sqlstate(error.code())
        || (error.code() == Some(&SqlState::UNIQUE_VIOLATION)
            && is_retryable_same_key_unique_constraint(
                error
                    .as_db_error()
                    .and_then(tokio_postgres::error::DbError::constraint),
            ))
}

fn is_retryable_sqlstate(code: Option<&SqlState>) -> bool {
    code.is_some_and(|code| {
        code == &SqlState::T_R_SERIALIZATION_FAILURE
            || code == &SqlState::T_R_DEADLOCK_DETECTED
            || code == &SqlState::LOCK_NOT_AVAILABLE
    })
}

fn is_retryable_same_key_unique_constraint(constraint: Option<&str>) -> bool {
    matches!(
        constraint,
        Some("beliefs_current_v1_exact_key_unique" | "belief_history_v1_revision_unique")
    )
}

const fn retry_budget_remains(attempt: usize) -> bool {
    attempt + 1 < MAX_PROJECTION_ATTEMPTS
}

const fn attempt_consumes_retry_budget(error: ProjectionAttemptError, attempt: usize) -> bool {
    matches!(error, ProjectionAttemptError::RetryableDatabaseConflict)
        && retry_budget_remains(attempt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engram_core::claim::{
        ClaimProposition, ClaimProvenance, ClaimStatus, EmbodimentConstraints, NewClaim, Predicate,
        PrivacyClass, Proposer, ProposerVersion, RecordedTime, ScopeDimensions, ScopeId,
        StructuredValue, WorldValidInterval,
    };
    use engram_core::claim_edge::{
        ClaimRelationKind, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey,
        EvidenceRelationKind, NewClaimEvidenceRelation, NewClaimRelation,
    };
    use engram_core::entity::{ActorId, EventId, Probability, ScopeValue, SiteId};
    use engram_state::starter::{StarterProfile, StarterProjectionTarget, ValidationTarget};
    use engram_validators::contract::{
        ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict,
    };

    #[test]
    fn subject_lock_discards_a_snapshot_that_would_wait_on_claim_append() {
        assert!(LOCK_SUBJECT_SQL.contains("status <> 'MERGED'"));
        assert!(LOCK_SUBJECT_SQL.ends_with("FOR UPDATE NOWAIT"));
        assert!(is_retryable_sqlstate(Some(&SqlState::LOCK_NOT_AVAILABLE)));
        assert!(attempt_consumes_retry_budget(
            ProjectionAttemptError::RetryableDatabaseConflict,
            0
        ));

        let source = include_str!("postgres.rs");
        let operation = source
            .split("async fn project_key_inner")
            .nth(1)
            .and_then(|rest| rest.split("impl ProjectionRepository").next())
            .expect("one projection attempt");
        assert!(operation.contains("IsolationLevel::Serializable"));
        assert!(
            operation.find("scope_and_lock_subject").unwrap()
                < operation.find("load_claims").unwrap()
        );

        let protocol = source
            .split("async fn scope_and_lock_subject")
            .nth(1)
            .and_then(|rest| rest.split("async fn load_claims").next())
            .expect("scope-and-lock protocol");
        assert_eq!(protocol.matches(".batch_execute(").count(), 2);
        assert_eq!(protocol.matches(".query_opt(").count(), 1);
        assert!(protocol.rfind(".batch_execute(").unwrap() < protocol.find(".query_opt(").unwrap());
        assert_eq!(
            postgres_setting_literal("house'\\hold"),
            "E'house''\\\\hold'"
        );
    }

    #[test]
    fn claim_loader_is_exact_scope_ordered_and_bounded() {
        let sql = claim_load_sql();

        for required in [
            "claim_contract_version = 1",
            "organization_scope_id IS NOT DISTINCT FROM $3",
            "scope_valid_from_seconds IS NOT DISTINCT FROM $9",
            "visibility_groups = $13",
            "candidate.object_entity_id IS NULL",
            "LEFT JOIN engram.entities AS visible_object",
            "visible_object.entity_id = candidate.object_entity_id",
            "visible_object.status <> 'MERGED'",
            "LEFT JOIN engram.events AS source_event",
            "source_event.event_id = candidate.source_event_id",
            "LEFT JOIN engram.event_admission_records AS source_admission",
            "source_admission.event_id = candidate.source_event_id",
            "LEFT JOIN engram.actors AS proposer",
            "proposer.actor_id = candidate.proposed_by_actor_id",
            "AS claim_parents_visible",
            "ORDER BY claim_id",
            "LIMIT $15",
        ] {
            assert!(sql.contains(required), "missing {required}");
        }
    }

    #[test]
    fn hidden_parent_visibility_fails_closed_instead_of_shrinking_input() {
        assert_eq!(
            require_complete_parent_visibility([true, false]),
            Err(ProjectionError::NotFound)
        );
        assert_eq!(require_complete_parent_visibility([true, true]), Ok(()));
    }

    #[test]
    fn complete_claim_input_requires_one_claim_without_rejecting_noncurrent_inputs() {
        let subject = entity_id(10);
        let future = ownership_claim(1, subject, entity_id(11), exact_timestamp(300, 1), None);
        let expired = ownership_claim(
            2,
            subject,
            entity_id(12),
            exact_timestamp(100, 1),
            Some(exact_timestamp(200, 1)),
        );

        assert_eq!(
            require_nonempty_claim_input(&[]),
            Err(ProjectionError::NotFound)
        );
        assert_eq!(require_nonempty_claim_input(&[future]), Ok(()));
        assert_eq!(require_nonempty_claim_input(&[expired]), Ok(()));
    }

    #[test]
    fn lineage_loader_requires_both_claim_endpoints_and_is_bounded() {
        let sql = lineage_load_sql();

        for required in [
            "edge.from_claim_id = ANY($1::uuid[])",
            "edge.to_claim_id = ANY($1::uuid[])",
            "LEFT JOIN engram.claims AS source_claim",
            "LEFT JOIN engram.claims AS target_claim",
            "LEFT JOIN engram.events AS source_event",
            "LEFT JOIN engram.event_admission_records AS source_admission",
            "LEFT JOIN engram.actors AS proposer",
            "LEFT JOIN engram.events AS evidence_event",
            "LEFT JOIN engram.event_admission_records AS evidence_admission",
            "LEFT JOIN engram.event_mcap_evidence_references AS evidence_reference",
            "AS lineage_parents_visible",
        ] {
            assert!(sql.contains(required), "missing {required}");
        }
        assert!(sql.contains("ORDER BY edge_id"));
        assert!(sql.contains("LIMIT $2"));
    }

    #[test]
    fn unchanged_probe_locks_the_exact_collision_safe_key() {
        assert!(SELECT_CURRENT_SQL.contains("stable_belief_key_sha256 = $1"));
        assert!(SELECT_CURRENT_SQL.contains("stable_belief_key_bytes = $2"));
        assert!(SELECT_CURRENT_SQL.contains("evaluated_at_seconds"));
        assert!(SELECT_CURRENT_SQL.contains("evaluated_at_nanos"));
        assert!(SELECT_CURRENT_SQL.contains("FOR UPDATE"));
    }

    #[test]
    fn correction_projected_postcondition_requires_exact_durable_value_and_lineage() {
        let load = committed_correction_sql();
        for required in [
            "correcting_claim.claim_contract_version = 1",
            "correction_edge.claim_edge_contract_version = 1",
            "correction_edge.edge_id = $2",
            "correction_edge.from_claim_id = correcting_claim.claim_id",
            "correction_edge.to_claim_id = $3",
            "correction_edge.edge_kind = 'CORRECTS'",
            "correction_edge.purpose_scope = correcting_claim.purpose_scope",
        ] {
            assert!(
                load.contains(required),
                "missing committed load: {required}"
            );
        }

        for required in [
            "current_belief.latest_belief_history_id = $2",
            "current_belief.projection_revision = $3",
            "current_belief.stable_belief_key_bytes = $4",
            "current_belief.stable_belief_key_sha256 = $5",
            "current_claim.claim_id = $6",
            "current_claim.relationship = 'SUPPORTS'",
            "current_edge.edge_id = $7",
            "correction_edge.from_claim_id = $6",
            "correction_edge.to_claim_id = $8",
            "correction_edge.edge_kind = 'CORRECTS'",
            "current_belief.selected_value_protobuf = $9",
            "current_belief.selected_value_sha256 = $10",
            "correcting_claim.object_entity_id = $11",
            "current_belief.evaluated_at_seconds = $12",
            "current_belief.evaluated_at_nanos = $13",
            "current_belief.purpose_scope = ARRAY[$14::text]",
            "current_belief.projection_profile = 'OWNED_BY_V1'",
        ] {
            assert!(
                CORRECTION_CURRENT_POSTCONDITION_SQL.contains(required),
                "missing postcondition: {required}"
            );
        }
    }

    #[test]
    fn current_write_rejects_older_evaluation_but_allows_equal_and_later() {
        let first = exact_timestamp(100, 999_999_999);
        let second = exact_timestamp(101, 0);

        assert_eq!(
            preflight_current_evaluation_time(first, second),
            Err(ProjectionError::Conflict)
        );
        assert_eq!(preflight_current_evaluation_time(second, second), Ok(()));
        assert_eq!(preflight_current_evaluation_time(second, first), Ok(()));

        let source = include_str!("postgres.rs");
        let persistence = source
            .split("async fn persist_projection")
            .nth(1)
            .and_then(|rest| rest.split("fn preflight_persistence_representation").next())
            .expect("persistence implementation");
        let regression_guard = persistence
            .find("preflight_current_evaluation_time(")
            .expect("evaluation regression guard");
        let history_write = persistence
            .find("INSERT_HISTORY_SQL")
            .expect("history write");
        assert!(regression_guard < history_write);
    }

    #[test]
    fn changed_revision_persists_exact_evaluation_sidecars() {
        for sql in [INSERT_HISTORY_SQL, INSERT_CURRENT_SQL, UPDATE_CURRENT_SQL] {
            assert!(sql.contains("evaluated_at_seconds"));
            assert!(sql.contains("evaluated_at_nanos"));
        }
        assert!(INSERT_HISTORY_SQL.contains("$35, $36"));
        assert!(
            INSERT_HISTORY_SQL.contains("engram.protobuf_timestamp_projection($37, $38), $37, $38")
        );
        assert!(INSERT_CURRENT_SQL.contains("history.evaluated_at_seconds"));
        assert!(INSERT_CURRENT_SQL.contains("history.evaluated_at_nanos"));
        assert!(UPDATE_CURRENT_SQL.contains("evaluated_at_seconds = history.evaluated_at_seconds"));
        assert!(UPDATE_CURRENT_SQL.contains("evaluated_at_nanos = history.evaluated_at_nanos"));
    }

    #[test]
    fn changed_revision_persists_bounded_exact_projection_input() {
        assert!(INSERT_HISTORY_SQL.contains("projection_input_v1_bytes"));
        assert!(INSERT_HISTORY_SQL.contains("replay_input_claim_count"));
        assert!(INSERT_HISTORY_SQL.contains("$17, $18, $19, $20, $18, $21"));
        let source = include_str!("postgres.rs");
        let persistence = source
            .split("async fn persist_projection")
            .nth(1)
            .and_then(|rest| rest.split("fn preflight_persistence_representation").next())
            .expect("persistence implementation");
        assert!(
            persistence
                .find("preflight_persistence_representation")
                .unwrap()
                < persistence.find("SELECT_CURRENT_SQL").unwrap()
        );
        assert!(
            persistence.find("&projection_input_v1_bytes").unwrap()
                < persistence.find("&projection_input_sha256").unwrap()
        );
        assert_eq!(preflight_projection_input_length(1), Ok(()));
        assert_eq!(preflight_projection_input_length(4_194_304), Ok(()));
        assert_eq!(
            preflight_projection_input_length(0),
            Err(ProjectionError::InputLimitExceeded)
        );
        assert_eq!(
            preflight_projection_input_length(4_194_305),
            Err(ProjectionError::InputLimitExceeded)
        );

        let claim = ownership_claim(
            1,
            entity_id(10),
            entity_id(11),
            exact_timestamp(100, 1),
            None,
        );
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                entity_id(10),
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                exact_timestamp(150, 9),
            ),
            vec![claim.clone(), claim],
            vec![],
            vec![],
            supported_validations(&[], exact_timestamp(150, 9)),
        );
        assert_eq!(
            CanonicalReplayMembership::new(&request)
                .unwrap()
                .counts()
                .unwrap()
                .claims,
            1
        );
    }

    #[test]
    fn changed_history_insert_is_the_outbox_trigger_point() {
        assert!(INSERT_HISTORY_SQL.contains("projection_output_sha256"));
        assert!(INSERT_HISTORY_SQL.contains("RETURNING belief_history_id"));
        assert!(!UPDATE_CURRENT_SQL.contains("INSERT INTO engram.belief_projection_outbox"));
    }

    #[test]
    fn changed_revision_persists_complete_typed_replay_membership_before_lineage() {
        for (sql, table, member) in [
            (
                INSERT_REPLAY_CLAIM_SQL,
                "belief_history_replay_claims",
                "claim_id",
            ),
            (
                INSERT_REPLAY_EDGE_SQL,
                "belief_history_replay_claim_edges",
                "edge_id",
            ),
            (
                INSERT_REPLAY_VALIDATOR_SQL,
                "belief_history_replay_validators",
                "validation_target_bytes",
            ),
        ] {
            assert!(sql.contains(table));
            assert!(sql.contains(member));
            assert!(sql.contains("belief_contract_version"));
            assert!(sql.contains("projection_revision"));
            assert!(sql.contains("purpose_scope"));
        }
        assert!(INSERT_REPLAY_CLAIM_SQL.contains("claim_contract_version"));
        assert!(INSERT_REPLAY_EDGE_SQL.contains("claim_edge_contract_version"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("evaluated_at_seconds"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("evaluated_at_nanos"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("validation_target_kind"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("target_claim_id"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("second_target_claim_id"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("relation_edge_id"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("canonical_result_bytes"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("canonical_result_sha256"));
        assert!(INSERT_REPLAY_VALIDATOR_SQL.contains("validator_input_sha256"));
        assert!(INSERT_HISTORY_SQL.contains("replay_input_claim_count"));
        assert!(INSERT_HISTORY_SQL.contains("replay_input_edge_count"));
        assert!(INSERT_HISTORY_SQL.contains("replay_input_validator_count"));
        assert!(INSERT_HISTORY_SQL.contains("visibility_groups"));
        assert!(INSERT_HISTORY_SQL.contains("projection_profile"));
        assert!(INSERT_HISTORY_SQL.contains("$57"));
        assert!(INSERT_CURRENT_SQL.contains("visibility_groups"));
        assert!(INSERT_CURRENT_SQL.contains("history.projection_profile"));
        assert!(UPDATE_CURRENT_SQL.contains("visibility_groups = history.visibility_groups"));
        assert!(!UPDATE_CURRENT_SQL.contains("projection_profile ="));
        for field in [
            "subject_entity_id",
            "predicate",
            "organization_scope_id",
            "household_scope_id",
            "user_scope_id",
            "robot_scope_id",
            "task_scope_id",
            "privacy_class",
        ] {
            assert!(INSERT_HISTORY_SQL.contains(field));
            assert!(INSERT_CURRENT_SQL.contains(&format!("history.{field}")));
        }
        for immutable_field in [
            "subject_entity_id",
            "predicate",
            "organization_scope_id",
            "household_scope_id",
            "user_scope_id",
            "robot_scope_id",
            "task_scope_id",
            "purpose_scope",
            "privacy_class",
        ] {
            assert!(!UPDATE_CURRENT_SQL.contains(&format!("{immutable_field} =")));
        }

        let source = include_str!("postgres.rs");
        let persistence = source
            .split("async fn persist_projection")
            .nth(1)
            .and_then(|rest| rest.split("fn preflight_persistence_representation").next())
            .expect("persistence implementation");
        assert!(
            persistence.find("insert_replay_membership(").unwrap()
                < persistence.find("insert_history_lineage(").unwrap()
        );
    }

    #[test]
    fn validator_preflight_rejects_claim_outside_loaded_exact_key() {
        let validator = BoundValidatorResult::new(
            engram_state::starter::ValidationTarget::claim(claim_id(1)),
            ExactTimestamp::new(1_700_000_000, 1).unwrap(),
            ValidatorResult::new(
                ValidatorKind::Schema,
                ValidatorVerdict::Unknown,
                [ReasonCode::ClaimSchemaUnavailable],
            )
            .unwrap(),
        );

        assert_eq!(
            preflight_validators(&[validator], &[], &[]),
            Err(ProjectionError::IneligibleValidatorInput)
        );
    }

    #[test]
    fn only_transaction_conflicts_are_retryable_and_budget_is_bounded() {
        assert!(is_retryable_sqlstate(Some(
            &SqlState::T_R_SERIALIZATION_FAILURE
        )));
        assert!(is_retryable_sqlstate(Some(
            &SqlState::T_R_DEADLOCK_DETECTED
        )));
        assert!(!is_retryable_sqlstate(Some(&SqlState::UNIQUE_VIOLATION)));
        assert!(!is_retryable_sqlstate(None));
        for constraint in [
            "beliefs_current_v1_exact_key_unique",
            "belief_history_v1_revision_unique",
        ] {
            assert!(is_retryable_same_key_unique_constraint(Some(constraint)));
            assert!(!ProjectionError::Conflict.to_string().contains(constraint));
        }
        for constraint in [
            "belief_history_pkey",
            "belief_current_claims_pkey",
            "unrelated_unique_constraint",
        ] {
            assert!(!is_retryable_same_key_unique_constraint(Some(constraint)));
        }
        assert!(!is_retryable_same_key_unique_constraint(None));
        assert!(retry_budget_remains(0));
        assert!(retry_budget_remains(2));
        assert!(!retry_budget_remains(3));
        assert_eq!(MAX_PROJECTION_ATTEMPTS, 4);
    }

    #[test]
    fn terminal_conflicts_do_not_consume_retry_budget() {
        let stored_time = exact_timestamp(101, 0);
        let requested_time = exact_timestamp(100, 999_999_999);
        let semantic_conflicts = [
            ProjectionAttemptError::from(
                preflight_current_evaluation_time(requested_time, stored_time)
                    .expect_err("older projection time is terminal"),
            ),
            ProjectionAttemptError::from(map_claim_store_error(ClaimStoreError::Conflict)),
        ];
        for terminal in semantic_conflicts {
            assert!(!attempt_consumes_retry_budget(terminal, 0));
            assert_eq!(terminal.into_public(), ProjectionError::Conflict);
        }

        let retryable = ProjectionAttemptError::RetryableDatabaseConflict;
        assert!(attempt_consumes_retry_budget(retryable, 0));
        assert!(attempt_consumes_retry_budget(retryable, 2));
        assert!(!attempt_consumes_retry_budget(retryable, 3));
        assert_eq!(retryable.into_public(), ProjectionError::Conflict);
    }

    #[test]
    fn encoded_revision_history_retains_prior_segment_full_lineage() {
        let evaluated_at = exact_timestamp(250, 9);
        let subject = entity_id(10);
        let alice_claim = ownership_claim(
            1,
            subject,
            entity_id(11),
            exact_timestamp(100, 1),
            Some(exact_timestamp(200, 2)),
        );
        let bob_claim = ownership_claim(2, subject, entity_id(12), exact_timestamp(200, 2), None);
        let alice_evidence = claim_evidence(31, alice_claim.claim_id(), 41);
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            vec![bob_claim.clone(), alice_claim.clone()],
            vec![],
            vec![alice_evidence],
            supported_validations(&[&alice_claim, &bob_claim], evaluated_at),
        );
        let projection = project_beliefs(&request).unwrap();
        let encoded = projection_snapshot_json(&request, &projection).unwrap();
        let alice_history = &encoded["history"][0];

        assert_eq!(
            alice_history["lineage"]["supporting_claim_ids"],
            json!([claim_uuid(alice_claim.claim_id())])
        );
        assert_eq!(
            alice_history["lineage"]["evidence_relations"][0]["claim_id"],
            json!(claim_uuid(alice_claim.claim_id()))
        );
        let validators = alice_history["lineage"]["validator_results"]
            .as_array()
            .unwrap();
        assert_eq!(validators.len(), 3);
        assert!(validators.iter().all(|entry| {
            entry["canonical_binding_hex"]
                .as_str()
                .is_some_and(|binding| !binding.is_empty())
                && entry["canonical_result"]
                    .as_str()
                    .is_some_and(|result| result.contains("verdict=SUPPORT"))
        }));
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one replay fixture proves complete membership, typed evidence, and determinism"
    )]
    fn replay_input_manifest_retains_future_inputs_and_canonical_unique_counts() {
        let evaluated_at = exact_timestamp(150, 9);
        let subject = entity_id(10);
        let current_claim =
            ownership_claim(1, subject, entity_id(11), exact_timestamp(100, 1), None);
        let future_claim =
            ownership_claim(2, subject, entity_id(12), exact_timestamp(200, 2), None);
        let future_relation = claim_relation(30, current_claim.claim_id(), future_claim.claim_id());
        let future_evidence = claim_evidence(31, future_claim.claim_id(), 41);
        let mut validations = supported_validations(&[&future_claim, &current_claim], evaluated_at);
        validations.push(validations[0].clone());
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            vec![
                future_claim.clone(),
                current_claim.clone(),
                future_claim.clone(),
            ],
            vec![future_relation.clone(), future_relation.clone()],
            vec![future_evidence.clone(), future_evidence.clone()],
            validations,
        );
        let projection = project_beliefs(&request).unwrap();
        assert!(!projection
            .current()
            .lineage()
            .supporting_claim_ids()
            .contains(&future_claim.claim_id()));

        let encoded = projection_snapshot_json(&request, &projection).unwrap();
        let archive = &encoded["replay_input_manifest"];
        assert_eq!(encoded["target"]["profile"], "OWNED_BY_V1");
        assert_eq!(archive["target"]["profile"], "OWNED_BY_V1");
        assert_eq!(archive["counts"]["claims"], 2);
        assert_eq!(archive["counts"]["claim_relations"], 1);
        assert_eq!(archive["counts"]["evidence_relations"], 1);
        assert_eq!(archive["counts"]["validator_results"], 8);
        assert_eq!(
            archive["projection_input_sha256"],
            hex_bytes(projection.input_hash().as_bytes())
        );
        assert_eq!(archive["target"]["evaluated_at"]["seconds"], 150);
        assert_eq!(archive["target"]["evaluated_at"]["nanos"], 9);
        assert!(archive["claims"].as_array().unwrap().iter().any(|entry| {
            entry["claim_id"] == json!(claim_uuid(future_claim.claim_id()))
                && entry["append_sha256"]
                    == json!(hex_bytes(future_claim.append_fingerprint().as_bytes()))
                && entry["recorded_at"]["seconds"] == 500
                && entry["recorded_at"]["nanos"] == 2
        }));
        assert_eq!(
            archive["claim_relations"][0]["source_claim_id"],
            json!(claim_uuid(current_claim.claim_id()))
        );
        assert_eq!(
            archive["evidence_relations"][0]["claim_id"],
            json!(claim_uuid(future_claim.claim_id()))
        );
        assert!(archive["validator_results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| {
                entry["target"]["claim_id"] == json!(claim_uuid(future_claim.claim_id()))
                    && entry["evaluated_at"]["seconds"] == 150
                    && entry["validator_kind"] == "SCHEMA"
                    && entry["validator_version"] == "engram.starter.schema/v0"
                    && entry["verdict"] == "SUPPORT"
                    && entry["reason_codes"] == json!(["CLAIM_SCHEMA_VALID"])
                    && entry["canonical_binding_hex"]
                        .as_str()
                        .is_some_and(|value| !value.is_empty())
                    && entry["canonical_result"]
                        .as_str()
                        .is_some_and(|value| value.contains("contract_version=0"))
            }));
        assert!(!encoded
            .to_string()
            .contains(&hex_bytes(projection.canonical_input_v1_bytes())));

        let reordered_request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            vec![current_claim.clone(), future_claim.clone()],
            vec![future_relation],
            vec![future_evidence],
            supported_validations(&[&current_claim, &future_claim], evaluated_at),
        );
        let reordered_projection = project_beliefs(&reordered_request).unwrap();
        let reordered_encoded =
            projection_snapshot_json(&reordered_request, &reordered_projection).unwrap();
        assert_eq!(
            projection.canonical_input_v1_bytes(),
            reordered_projection.canonical_input_v1_bytes()
        );
        assert_eq!(
            archive, &reordered_encoded["replay_input_manifest"],
            "arrival order and exact duplicates cannot change the archive"
        );
    }

    #[test]
    fn replay_input_manifest_fails_closed_on_conflicting_duplicate_identity() {
        let subject = entity_id(10);
        let first = ownership_claim(1, subject, entity_id(11), exact_timestamp(100, 1), None);
        let conflicting = ownership_claim(1, subject, entity_id(12), exact_timestamp(100, 1), None);

        assert_eq!(
            canonical_archive_claims(&[first, conflicting]).unwrap_err(),
            ProjectionError::InvalidStoredState
        );
    }

    #[test]
    fn canonical_replay_membership_deduplicates_every_typed_input_class() {
        let evaluated_at = exact_timestamp(150, 9);
        let subject = entity_id(10);
        let current_claim =
            ownership_claim(1, subject, entity_id(11), exact_timestamp(100, 1), None);
        let future_claim =
            ownership_claim(2, subject, entity_id(12), exact_timestamp(200, 2), None);
        let relation = claim_relation(30, current_claim.claim_id(), future_claim.claim_id());
        let evidence = claim_evidence(31, future_claim.claim_id(), 41);
        let validators = supported_validations(&[&current_claim, &future_claim], evaluated_at);
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            vec![current_claim.clone(), future_claim.clone(), future_claim],
            vec![relation.clone(), relation],
            vec![evidence.clone(), evidence],
            validators
                .iter()
                .cloned()
                .chain(std::iter::once(validators[0].clone()))
                .collect(),
        );

        let membership = CanonicalReplayMembership::new(&request).unwrap();
        let counts = membership.counts().unwrap();
        assert_eq!(
            counts,
            ReplayMembershipCounts {
                claims: 2,
                claim_relations: 1,
                evidence_relations: 1,
                validator_results: 8,
            }
        );
        assert_eq!(counts.edges(), Ok(2));
        assert!(membership.claims.contains_key(&current_claim.claim_id()));
    }

    #[test]
    fn canonical_replay_membership_rejects_cross_kind_edge_identity_collision() {
        let evaluated_at = exact_timestamp(150, 9);
        let subject = entity_id(10);
        let current_claim =
            ownership_claim(1, subject, entity_id(11), exact_timestamp(100, 1), None);
        let future_claim =
            ownership_claim(2, subject, entity_id(12), exact_timestamp(200, 2), None);
        let relation = claim_relation(30, current_claim.claim_id(), future_claim.claim_id());
        let evidence = claim_evidence(30, future_claim.claim_id(), 41);
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            vec![current_claim.clone(), future_claim.clone()],
            vec![relation],
            vec![evidence],
            supported_validations(&[&current_claim, &future_claim], evaluated_at),
        );

        assert_eq!(
            CanonicalReplayMembership::new(&request).unwrap_err(),
            ProjectionError::InvalidStoredState
        );
    }

    #[test]
    fn replay_validator_target_columns_preserve_native_claim_and_edge_membership() {
        let first = claim_id(1);
        let second = claim_id(2);
        let edge = edge_id(30);

        assert_eq!(
            replay_validator_target_columns(ValidationTarget::claim(first)),
            ("CLAIM", claim_uuid(first), None, None)
        );
        assert_eq!(
            replay_validator_target_columns(
                ValidationTarget::claim_pair(first, second, Some(edge)).unwrap()
            ),
            (
                "CLAIM_PAIR",
                claim_uuid(first),
                Some(claim_uuid(second)),
                Some(edge_uuid(edge)),
            )
        );
        assert_eq!(
            replay_validator_target_columns(
                ValidationTarget::claim_pair(second, first, None).unwrap()
            ),
            (
                "CLAIM_PAIR",
                claim_uuid(first),
                Some(claim_uuid(second)),
                None,
            ),
            "pair ordering is canonical and the relation edge is optional"
        );
    }

    #[test]
    fn disputed_projection_over_persistence_alternative_cap_fails_typed_preflight() {
        let evaluated_at = exact_timestamp(250, 9);
        let subject = entity_id(10);
        let claims = (1..=65)
            .map(|ordinal| {
                ownership_claim(
                    ordinal,
                    subject,
                    entity_id(100 + ordinal),
                    exact_timestamp(100, 1),
                    None,
                )
            })
            .collect::<Vec<_>>();
        let claim_refs = claims.iter().collect::<Vec<_>>();
        let validations = supported_validations(&claim_refs, evaluated_at);
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            claims,
            vec![],
            vec![],
            validations,
        );
        let projection = project_beliefs(&request).unwrap();

        assert_eq!(projection.current().alternatives().len(), 65);
        assert_eq!(
            preflight_persistence_representation(&projection),
            Err(ProjectionError::InputLimitExceeded)
        );
    }

    #[test]
    fn canonical_projection_over_persistence_byte_cap_fails_typed_preflight() {
        let evaluated_at = exact_timestamp(2_200, 9);
        let subject = entity_id(250);
        let mut claims = (1..=200)
            .map(|ordinal| {
                ownership_claim(
                    ordinal,
                    subject,
                    entity_id(ordinal),
                    exact_timestamp(1_000 + i64::from(ordinal), 1),
                    Some(exact_timestamp(2_000, 2)),
                )
            })
            .collect::<Vec<_>>();
        claims.push(ownership_claim(
            201,
            subject,
            entity_id(201),
            exact_timestamp(2_100, 3),
            None,
        ));
        let claim_refs = claims.iter().collect::<Vec<_>>();
        let validations = supported_validations(&claim_refs, evaluated_at);
        let request = StarterProjectionRequest::new(
            StarterProjectionTarget::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                claim_scope(),
                StarterProfile::OwnedByV1,
                evaluated_at,
            ),
            claims,
            vec![],
            vec![],
            validations,
        );
        let projection = project_beliefs(&request).unwrap();

        assert!(projection.current().alternatives().is_empty());
        assert!(projection.canonical_v1_bytes().len() > 4_194_304);
        assert_eq!(
            preflight_persistence_representation(&projection),
            Err(ProjectionError::InputLimitExceeded)
        );
    }

    #[test]
    fn exact_value_byte_caps_fail_typed_before_insert() {
        assert_eq!(
            preflight_exact_value_lengths(Some(1_048_576), &[1_048_576; 4]),
            Ok(())
        );
        assert_eq!(
            preflight_exact_value_lengths(Some(1_048_577), &[]),
            Err(ProjectionError::InputLimitExceeded)
        );
        assert_eq!(
            preflight_exact_value_lengths(None, &[1_048_577]),
            Err(ProjectionError::InputLimitExceeded)
        );
        assert_eq!(
            preflight_exact_value_lengths(None, &[1_048_576; 5]),
            Err(ProjectionError::InputLimitExceeded)
        );
    }

    fn ownership_claim(
        suffix: u8,
        subject: EntityId,
        owner: EntityId,
        start: ExactTimestamp,
        end: Option<ExactTimestamp>,
    ) -> Claim {
        let append = NewClaim::new(
            claim_id(suffix),
            ClaimProposition::new(
                subject,
                Predicate::new("owned_by").unwrap(),
                ScalarValue::Entity(owner),
                None,
            ),
            WorldValidInterval::new(start, end).unwrap(),
            ClaimProvenance::new(
                event_id(suffix),
                actor_id(3),
                Proposer::Service(ProposerVersion::new("projection-test/v1").unwrap()),
            ),
            claim_scope(),
            EmbodimentConstraints::new(vec![]).unwrap(),
            None,
            Probability::new(0.8).unwrap(),
            ClaimStatus::Raw,
            StructuredValue::empty(),
        )
        .unwrap();
        Claim::record(
            append,
            RecordedTime::new(exact_timestamp(500, u32::from(suffix))),
        )
    }

    fn claim_relation(
        suffix: u8,
        source_claim_id: ClaimId,
        target_claim_id: ClaimId,
    ) -> ClaimRelation {
        ClaimRelation::record(
            NewClaimRelation::new(
                edge_id(suffix),
                source_claim_id,
                target_claim_id,
                ClaimRelationKind::Contradicts,
                EdgeProvenance::new(
                    ClaimProvenance::new(
                        event_id(suffix),
                        actor_id(3),
                        Proposer::Service(ProposerVersion::new("projection-test/v1").unwrap()),
                    ),
                    None,
                ),
                EdgeScope::new(scope_id(4), site_id(4), scope_value("projection-test")),
                StructuredValue::empty(),
            )
            .unwrap(),
            RecordedTime::new(exact_timestamp(600, u32::from(suffix))),
        )
    }

    fn claim_evidence(suffix: u8, claim_id: ClaimId, event_suffix: u8) -> ClaimEvidenceRelation {
        ClaimEvidenceRelation::record(
            NewClaimEvidenceRelation::new(
                edge_id(suffix),
                claim_id,
                EventEvidenceReferenceKey::new(event_id(event_suffix), 0).unwrap(),
                EvidenceRelationKind::Supports,
                EdgeProvenance::new(
                    ClaimProvenance::new(
                        event_id(suffix),
                        actor_id(3),
                        Proposer::Service(ProposerVersion::new("projection-test/v1").unwrap()),
                    ),
                    None,
                ),
                EdgeScope::new(scope_id(4), site_id(4), scope_value("projection-test")),
                StructuredValue::empty(),
            ),
            RecordedTime::new(exact_timestamp(600, u32::from(suffix))),
        )
    }

    fn supported_validations(
        claims: &[&Claim],
        evaluated_at: ExactTimestamp,
    ) -> Vec<BoundValidatorResult> {
        claims
            .iter()
            .flat_map(|claim| {
                let claim_id = claim.claim_id();
                let mut results = [
                    (ValidatorKind::Schema, ReasonCode::ClaimSchemaValid),
                    (ValidatorKind::Signature, ReasonCode::SourceSignatureValid),
                    (
                        ValidatorKind::SourceRegistration,
                        ReasonCode::SourcePolicyMatchedLocalCandidate,
                    ),
                ]
                .into_iter()
                .map(|(kind, reason)| bound_result(claim_id, evaluated_at, kind, reason))
                .collect::<Vec<_>>();
                let (verdict, reason) = if claim.valid_time().contains(evaluated_at) {
                    (ValidatorVerdict::Support, ReasonCode::ClaimCurrent)
                } else if evaluated_at < claim.valid_time().start() {
                    (ValidatorVerdict::Unknown, ReasonCode::ClaimNotYetValid)
                } else {
                    (ValidatorVerdict::Unknown, ReasonCode::ClaimExpired)
                };
                results.push(BoundValidatorResult::new(
                    ValidationTarget::claim(claim_id),
                    evaluated_at,
                    ValidatorResult::new(ValidatorKind::Expiry, verdict, [reason]).unwrap(),
                ));
                results
            })
            .collect()
    }

    fn bound_result(
        claim_id: ClaimId,
        evaluated_at: ExactTimestamp,
        kind: ValidatorKind,
        reason: ReasonCode,
    ) -> BoundValidatorResult {
        BoundValidatorResult::new(
            ValidationTarget::claim(claim_id),
            evaluated_at,
            ValidatorResult::new(kind, ValidatorVerdict::Support, [reason]).unwrap(),
        )
    }

    fn claim_scope() -> ClaimScope {
        ClaimScope::new(
            site_id(4),
            ScopeDimensions::new(scope_id(4), None, None, None, None, None),
            scope_value("projection-test"),
            None,
            vec![],
            PrivacyClass::SiteInternal,
        )
        .unwrap()
    }

    fn exact_timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
        ExactTimestamp::new(seconds, nanos).unwrap()
    }

    fn entity_id(suffix: u8) -> EntityId {
        EntityId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn event_id(suffix: u8) -> EventId {
        EventId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn actor_id(suffix: u8) -> ActorId {
        ActorId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn edge_id(suffix: u8) -> EdgeId {
        EdgeId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn scope_id(suffix: u8) -> ScopeId {
        ScopeId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn site_id(suffix: u8) -> SiteId {
        SiteId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    fn scope_value(value: &str) -> ScopeValue {
        ScopeValue::new(value).unwrap()
    }

    fn claim_id(suffix: u8) -> ClaimId {
        ClaimId::from_bytes(uuid_v7(suffix)).unwrap()
    }

    const fn uuid_v7(suffix: u8) -> [u8; 16] {
        [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
    }
}
