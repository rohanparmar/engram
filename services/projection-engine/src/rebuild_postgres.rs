//! Read-only `PostgreSQL` adapter for isolated Belief rebuild verification.

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    ClaimScope, ExactTimestamp, Predicate, PrivacyClass, ScopeDimensions, ScopeId, Sha256Digest,
    WorldValidInterval,
};
use engram_core::claim_edge::{ClaimEvidenceRelation, ClaimRelation, EdgeId};
use engram_core::entity::{ClaimId, EntityId, ScopeValue, SiteId};
use engram_hub::claims::{
    canonical_claim_from_row, canonical_v1_lineage_from_row, scope_claim_transaction,
    CanonicalV1LineageEntry, CANONICAL_CLAIM_SELECT_COLUMNS, CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use engram_state::belief::starter_projection_artifact_receipt;
use engram_state::starter::{
    project_beliefs, BoundValidatorResult, StarterProfile, StarterProjectionRequest,
    StarterProjectionTarget, ValidationTarget,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::rebuild::{
    rebuild_and_sign, CurrentProjection, ImmutableRevision, LoadedRebuildState, RebuildError,
    RebuildPoint, RebuildRequest, SignedRebuildReport,
};

mod world_read;
pub use world_read::{
    read_world_memory, read_world_memory_diff, VerifiedWorldRevision, WorldDiffRequest,
    WorldDiffResult, WorldReadEntry, WorldReadRequest, WorldReadResult,
};

const MAX_REBUILD_REVISIONS: usize = 10_000;
const MAX_REPLAY_CLAIMS: usize = 256;
const MAX_REPLAY_EDGES: usize = 1_024;
const MAX_REPLAY_VALIDATORS: usize = 4_096;

const REVISION_COLUMNS: &str = "
        belief_id, belief_history_id, projection_revision,
        stable_belief_key_bytes, stable_belief_key_sha256,
        projection_input_v1_bytes, projection_input_sha256,
        canonical_v1_bytes, projection_output_sha256,
        evaluated_at_seconds, evaluated_at_nanos,
        replay_input_claim_count, replay_input_edge_count,
        replay_input_validator_count,
        subject_entity_id, predicate, organization_scope_id,
        household_scope_id, user_scope_id, robot_scope_id, task_scope_id,
        purpose_scope, scope_valid_from_seconds, scope_valid_from_nanos,
        scope_valid_until_seconds, scope_valid_until_nanos,
        visibility_groups, privacy_class::text, projection_profile,
        projection_artifact_name, projection_version,
        projection_artifact_sha256, adjudicator_artifact_name,
        adjudicator_version, adjudicator_artifact_sha256,
        recorded_at_seconds, recorded_at_nanos";

fn revision_heads_sql() -> String {
    format!(
        "SELECT {REVISION_COLUMNS}
     FROM (
        SELECT DISTINCT ON (
            stable_belief_key_sha256,
            stable_belief_key_bytes
        )
            *
        FROM engram.belief_history
        WHERE tenant_id = engram.current_tenant_id()
          AND site_id = engram.current_site_id()
          AND purpose_scope = ARRAY[$1::text]
          AND belief_contract_version = 1
          AND (
                $2::bigint IS NULL
                OR (recorded_at_seconds, recorded_at_nanos)
                    <= ($2::bigint, $3::integer)
          )
        ORDER BY stable_belief_key_sha256, stable_belief_key_bytes,
                 projection_revision DESC, belief_history_id DESC
     ) AS latest
     ORDER BY stable_belief_key_sha256, stable_belief_key_bytes,
              projection_revision, belief_history_id
     LIMIT $4"
    )
}

const CURRENT_PROJECTIONS_SQL: &str = "SELECT
        belief_id, latest_belief_history_id, projection_revision,
        stable_belief_key_bytes, stable_belief_key_sha256,
        canonical_v1_bytes, projection_output_sha256
     FROM engram.beliefs_current
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND purpose_scope = ARRAY[$1::text]
       AND belief_contract_version = 1
     ORDER BY stable_belief_key_sha256, stable_belief_key_bytes,
              projection_revision, belief_id
     LIMIT $2";

const REPLAY_VALIDATORS_SQL: &str = "SELECT
        validator_kind, validation_target_bytes, validation_target_sha256,
        validation_target_kind, target_claim_id, second_target_claim_id,
        relation_edge_id, evaluated_at_seconds, evaluated_at_nanos,
        validator_contract_version, validator_version, verdict, reason_codes,
        canonical_result_bytes, canonical_result_sha256,
        validator_input_sha256
     FROM engram.belief_history_replay_validators
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND belief_history_id = $1
       AND belief_contract_version = 1
       AND purpose_scope = ARRAY[$2::text]
     ORDER BY validator_kind, validation_target_sha256,
              validation_target_bytes, evaluated_at_seconds,
              evaluated_at_nanos
     LIMIT $3";

const SNAPSHOT_CLOCK_SQL: &str = "SELECT
        floor(extract(epoch FROM exact_clock))::bigint,
        ((extract(epoch FROM exact_clock)
            - floor(extract(epoch FROM exact_clock))) * 1000000000)::integer
     FROM (SELECT clock_timestamp() AS exact_clock) AS rebuild_clock";

/// Rebuilds the selected immutable history in one scoped, read-only snapshot
/// and returns its signed verification report.
///
/// This operation never reads JSON replay manifests and never writes current
/// or historical projection state.
///
/// # Errors
///
/// Returns a redacted [`RebuildError`] for invalid or unavailable durable
/// replay input, a bounded-resource failure, projection failure, database
/// failure, or report-signing failure.
pub async fn rebuild_beliefs(
    client: &mut Client,
    request: &RebuildRequest,
    signing_key: &SigningKey,
) -> Result<SignedRebuildReport, RebuildError> {
    let transaction = client
        .build_transaction()
        .isolation_level(IsolationLevel::Serializable)
        .read_only(true)
        .deferrable(true)
        .start()
        .await
        .map_err(|_| RebuildError::Database)?;
    scope_claim_transaction(&transaction, request.context())
        .await
        .map_err(|_| RebuildError::Database)?;
    require_legacy_visibility(&transaction).await?;

    let signed_at = snapshot_clock(&transaction).await?;
    let heads = load_revision_heads(&transaction, request).await?;
    let mut expected = Vec::with_capacity(heads.len());
    for head in heads {
        let (immutable, diverged) = rebuild_revision(&transaction, request, head).await?;
        expected.push(immutable);
        if diverged {
            break;
        }
    }

    let current = if matches!(request.point(), RebuildPoint::Current) {
        load_current_projections(&transaction, request).await?
    } else {
        Vec::new()
    };
    transaction
        .commit()
        .await
        .map_err(|_| RebuildError::Database)?;

    rebuild_and_sign(
        request,
        LoadedRebuildState::new(expected, current),
        signing_key,
        signed_at,
    )
}

async fn snapshot_clock(transaction: &Transaction<'_>) -> Result<ExactTimestamp, RebuildError> {
    let row = transaction
        .query_one(SNAPSHOT_CLOCK_SQL, &[])
        .await
        .map_err(|_| RebuildError::Database)?;
    exact_timestamp(&row, 0, 1)
}

async fn load_revision_heads(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
) -> Result<Vec<RevisionHead>, RebuildError> {
    let (cutoff_seconds, cutoff_nanos) = match request.point() {
        RebuildPoint::Current => (None, None),
        RebuildPoint::RecordedThrough(cutoff) => (
            Some(cutoff.seconds()),
            Some(i32::try_from(cutoff.nanos()).map_err(|_| RebuildError::InvalidStoredState)?),
        ),
    };
    let limit =
        i64::try_from(MAX_REBUILD_REVISIONS + 1).map_err(|_| RebuildError::InvalidStoredState)?;
    let rows = transaction
        .query(
            &revision_heads_sql(),
            &[
                &request.context().purpose(),
                &cutoff_seconds,
                &cutoff_nanos,
                &limit,
            ],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    if rows.len() > MAX_REBUILD_REVISIONS {
        return Err(RebuildError::InputLimitExceeded);
    }
    rows.iter().map(RevisionHead::from_row).collect()
}

async fn rebuild_revision(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
    head: RevisionHead,
) -> Result<(ImmutableRevision, bool), RebuildError> {
    macro_rules! reportable_stored_failure {
        ($result:expr) => {
            match $result {
                Ok(value) => value,
                Err(error) if is_reportable_stored_failure(error) => {
                    return Ok((head.stored_mismatch_revision()?, true));
                }
                Err(error) => return Err(error),
            }
        };
    }

    let pure_request =
        reportable_stored_failure!(load_revision_input(transaction, request, &head).await);
    let rebuilt = reportable_stored_failure!(
        project_beliefs(&pure_request).map_err(|_| RebuildError::Projection)
    );
    let rebuilt_input_bytes = rebuilt.canonical_input_v1_bytes().to_vec();
    let rebuilt_output_bytes = rebuilt.canonical_v1_bytes().to_vec();
    let rebuilt_input_sha256: [u8; 32] = Sha256::digest(&rebuilt_input_bytes).into();
    let rebuilt_output_sha256: [u8; 32] = Sha256::digest(&rebuilt_output_bytes).into();
    let diverged = head.expected_input_bytes != rebuilt_input_bytes
        || head.expected_input_sha256 != rebuilt_input_sha256
        || head.expected_output_bytes != rebuilt_output_bytes
        || head.expected_output_sha256 != rebuilt_output_sha256;

    let revision = ImmutableRevision::new(
        head.belief_id,
        head.history_id,
        head.revision,
        head.stable_key_bytes,
        head.stable_key_sha256,
        head.expected_input_bytes,
        head.expected_input_sha256,
        rebuilt_input_bytes,
        head.expected_output_bytes,
        head.expected_output_sha256,
        rebuilt_output_bytes,
    )?;
    Ok((revision, diverged))
}

async fn load_revision_input(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
    head: &RevisionHead,
) -> Result<StarterProjectionRequest, RebuildError> {
    let target = head.target(request)?;
    if head.preflight_mismatch
        || target.canonical_key_bytes() != head.stable_key_bytes
        || target.key_hash().into_bytes() != head.stable_key_sha256
    {
        return Err(RebuildError::InvalidStoredState);
    }
    let claims = load_replay_claims(
        transaction,
        head.history_id,
        head.expected_claim_count,
        request,
    )
    .await?;
    if let Some(claim) = claims.first() {
        crate::postgres::require_generic_projection_sources(
            transaction,
            Uuid::from_bytes(claim.claim_id().into_bytes()),
        )
        .await
        .map_err(map_source_origin_error)?;
    }
    let (relations, evidence) = load_replay_edges(
        transaction,
        head.history_id,
        head.expected_edge_count,
        request,
    )
    .await?;
    let validators = load_replay_validators(
        transaction,
        head.history_id,
        head.expected_validator_count,
        request,
    )
    .await?;
    Ok(StarterProjectionRequest::new(
        target, claims, relations, evidence, validators,
    ))
}

const fn is_reportable_stored_failure(error: RebuildError) -> bool {
    matches!(
        error,
        RebuildError::InvalidStoredState | RebuildError::Projection
    )
}

async fn require_legacy_visibility(transaction: &Transaction<'_>) -> Result<(), RebuildError> {
    crate::postgres::require_generic_projection_visibility(transaction)
        .await
        .map_err(map_source_origin_error)
}

const fn map_source_origin_error(error: crate::ProjectionError) -> RebuildError {
    match error {
        crate::ProjectionError::InputLimitExceeded => RebuildError::InputLimitExceeded,
        crate::ProjectionError::Database => RebuildError::Database,
        _ => RebuildError::ImmutableInputUnavailable,
    }
}

async fn load_current_projections(
    transaction: &Transaction<'_>,
    request: &RebuildRequest,
) -> Result<Vec<CurrentProjection>, RebuildError> {
    let limit =
        i64::try_from(MAX_REBUILD_REVISIONS + 1).map_err(|_| RebuildError::InvalidStoredState)?;
    let rows = transaction
        .query(
            CURRENT_PROJECTIONS_SQL,
            &[&request.context().purpose(), &limit],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    if rows.len() > MAX_REBUILD_REVISIONS {
        return Err(RebuildError::InputLimitExceeded);
    }
    rows.iter().map(current_from_row).collect()
}

async fn load_replay_claims(
    transaction: &Transaction<'_>,
    history_id: Uuid,
    expected_count: usize,
    request: &RebuildRequest,
) -> Result<Vec<engram_core::claim::Claim>, RebuildError> {
    let limit =
        i64::try_from(MAX_REPLAY_CLAIMS + 1).map_err(|_| RebuildError::InvalidStoredState)?;
    let rows = transaction
        .query(
            &replay_claims_sql(),
            &[
                &history_id,
                &request.context().purpose(),
                &limit,
                &matches!(request.point(), RebuildPoint::RecordedThrough(_)),
            ],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    if rows.len() > MAX_REPLAY_CLAIMS {
        return Err(RebuildError::InputLimitExceeded);
    }
    if rows.len() != expected_count {
        return Err(RebuildError::ImmutableInputUnavailable);
    }
    require_parent_visibility(&rows, "claim_parents_visible")?;
    rows.iter()
        .map(|row| canonical_claim_from_row(row).map_err(|_| RebuildError::InvalidStoredState))
        .collect()
}

async fn load_replay_edges(
    transaction: &Transaction<'_>,
    history_id: Uuid,
    expected_count: usize,
    request: &RebuildRequest,
) -> Result<(Vec<ClaimRelation>, Vec<ClaimEvidenceRelation>), RebuildError> {
    let limit =
        i64::try_from(MAX_REPLAY_EDGES + 1).map_err(|_| RebuildError::InvalidStoredState)?;
    let rows = transaction
        .query(
            &replay_edges_sql(),
            &[&history_id, &request.context().purpose(), &limit],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    if rows.len() > MAX_REPLAY_EDGES {
        return Err(RebuildError::InputLimitExceeded);
    }
    if rows.len() != expected_count {
        return Err(RebuildError::ImmutableInputUnavailable);
    }
    require_parent_visibility(&rows, "lineage_parents_visible")?;
    let mut relations = Vec::new();
    let mut evidence = Vec::new();
    for row in &rows {
        match canonical_v1_lineage_from_row(row).map_err(|_| RebuildError::InvalidStoredState)? {
            CanonicalV1LineageEntry::Claim(value) => relations.push(value),
            CanonicalV1LineageEntry::Evidence(value) => evidence.push(value),
        }
    }
    Ok((relations, evidence))
}

async fn load_replay_validators(
    transaction: &Transaction<'_>,
    history_id: Uuid,
    expected_count: usize,
    request: &RebuildRequest,
) -> Result<Vec<BoundValidatorResult>, RebuildError> {
    let limit =
        i64::try_from(MAX_REPLAY_VALIDATORS + 1).map_err(|_| RebuildError::InvalidStoredState)?;
    let rows = transaction
        .query(
            REPLAY_VALIDATORS_SQL,
            &[&history_id, &request.context().purpose(), &limit],
        )
        .await
        .map_err(|_| RebuildError::Database)?;
    if rows.len() > MAX_REPLAY_VALIDATORS {
        return Err(RebuildError::InputLimitExceeded);
    }
    if rows.len() != expected_count {
        return Err(RebuildError::ImmutableInputUnavailable);
    }
    rows.iter().map(validator_from_row).collect()
}

fn replay_claims_sql() -> String {
    format!(
        "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, claim_parents_visible
         FROM (
            SELECT candidate.*,
                (
                    (candidate.object_entity_id IS NULL
                        OR visible_object.entity_id IS NOT NULL)
                    AND subject_entity.entity_id IS NOT NULL
                    AND source_event.event_id IS NOT NULL
                    AND source_admission.event_id IS NOT NULL
                    AND proposer.actor_id IS NOT NULL
                ) AS claim_parents_visible
            FROM engram.belief_history_replay_claims AS replay
            JOIN engram.claims AS candidate
              ON candidate.tenant_id = replay.tenant_id
             AND candidate.site_id = replay.site_id
             AND candidate.claim_id = replay.claim_id
             AND candidate.claim_contract_version = replay.claim_contract_version
             AND candidate.purpose_scope = replay.purpose_scope
            LEFT JOIN engram.entities AS subject_entity
              ON subject_entity.tenant_id = candidate.tenant_id
             AND subject_entity.site_id = candidate.site_id
             AND subject_entity.entity_id = candidate.subject_entity_id
             AND ($4::boolean OR subject_entity.status <> 'MERGED')
            LEFT JOIN engram.entities AS visible_object
              ON visible_object.tenant_id = candidate.tenant_id
             AND visible_object.site_id = candidate.site_id
             AND visible_object.entity_id = candidate.object_entity_id
             AND ($4::boolean OR visible_object.status <> 'MERGED')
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
            WHERE replay.tenant_id = engram.current_tenant_id()
              AND replay.site_id = engram.current_site_id()
              AND replay.belief_history_id = $1
              AND replay.belief_contract_version = 1
              AND replay.purpose_scope = ARRAY[$2::text]
            ORDER BY candidate.claim_id
            LIMIT $3
         ) AS canonical_replay_claims
         ORDER BY claim_id"
    )
}

fn replay_edges_sql() -> String {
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
                        (edge.to_claim_id IS NOT NULL
                            AND target_claim.claim_id IS NOT NULL)
                        OR (edge.to_claim_id IS NULL
                            AND edge.target_event_id IS NOT NULL
                            AND evidence_event.event_id IS NOT NULL
                            AND evidence_admission.event_id IS NOT NULL
                            AND evidence_reference.event_id IS NOT NULL)
                    )
                ) AS lineage_parents_visible
            FROM engram.belief_history_replay_claim_edges AS replay
            JOIN engram.claim_edges AS edge
              ON edge.tenant_id = replay.tenant_id
             AND edge.site_id = replay.site_id
             AND edge.edge_id = replay.edge_id
             AND edge.claim_edge_contract_version = replay.claim_edge_contract_version
             AND edge.purpose_scope = replay.purpose_scope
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
             AND evidence_reference.reference_ordinal = edge.target_evidence_reference_ordinal
            WHERE replay.tenant_id = engram.current_tenant_id()
              AND replay.site_id = engram.current_site_id()
              AND replay.belief_history_id = $1
              AND replay.belief_contract_version = 1
              AND replay.purpose_scope = ARRAY[$2::text]
            ORDER BY edge.edge_id
            LIMIT $3
         ) AS canonical_replay_edges
         ORDER BY edge_id"
    )
}

fn require_parent_visibility(rows: &[Row], field: &'static str) -> Result<(), RebuildError> {
    if rows
        .iter()
        .all(|row| matches!(row.try_get::<_, bool>(field), Ok(true)))
    {
        Ok(())
    } else {
        Err(RebuildError::ImmutableInputUnavailable)
    }
}

struct RevisionHead {
    belief_id: Uuid,
    history_id: Uuid,
    revision: u64,
    stable_key_bytes: Vec<u8>,
    stable_key_sha256: [u8; 32],
    expected_input_bytes: Vec<u8>,
    expected_input_sha256: [u8; 32],
    expected_output_bytes: Vec<u8>,
    expected_output_sha256: [u8; 32],
    evaluated_at: ExactTimestamp,
    expected_claim_count: usize,
    expected_edge_count: usize,
    expected_validator_count: usize,
    subject_entity_id: Uuid,
    predicate: String,
    organization_scope_id: Option<Uuid>,
    household_scope_id: Option<Uuid>,
    user_scope_id: Option<Uuid>,
    robot_scope_id: Option<Uuid>,
    task_scope_id: Option<Uuid>,
    purpose_scope: Vec<String>,
    scope_from: Option<(i64, i32)>,
    scope_until: Option<(i64, i32)>,
    visibility_groups: Vec<String>,
    privacy_class: String,
    projection_profile: String,
    preflight_mismatch: bool,
}

impl RevisionHead {
    fn from_row(row: &Row) -> Result<Self, RebuildError> {
        let projection_artifact = starter_projection_artifact_receipt();
        let profile = StarterProfile::from_name(
            row.try_get::<_, &str>(28)
                .map_err(|_| RebuildError::InvalidStoredState)?,
        )
        .ok_or(RebuildError::InvalidStoredState)?;
        let adjudicator_artifact = profile.adjudicator_artifact();
        let artifact_mismatch = row
            .try_get::<_, &str>(29)
            .map_err(|_| RebuildError::InvalidStoredState)?
            != projection_artifact.name()
            || row
                .try_get::<_, &str>(30)
                .map_err(|_| RebuildError::InvalidStoredState)?
                != projection_artifact.version()
            || row_digest(row, 31)? != projection_artifact.content_hash().into_bytes()
            || row
                .try_get::<_, &str>(32)
                .map_err(|_| RebuildError::InvalidStoredState)?
                != adjudicator_artifact.name()
            || row
                .try_get::<_, &str>(33)
                .map_err(|_| RebuildError::InvalidStoredState)?
                != adjudicator_artifact.version()
            || row_digest(row, 34)? != adjudicator_artifact.content_hash().into_bytes();
        let stable_key_bytes = row_bytes(row, 3)?;
        let stable_key_sha256 = row_digest(row, 4)?;
        let computed_stable_key_sha256: [u8; 32] = Sha256::digest(&stable_key_bytes).into();
        let preflight_mismatch =
            artifact_mismatch || computed_stable_key_sha256 != stable_key_sha256;
        let belief_id = row_uuid(row, 0)?;
        let history_id = row_uuid(row, 1)?;
        let subject_entity_id = row_uuid(row, 14)?;
        entity_id(subject_entity_id)?;
        let organization_scope_id = optional_uuid(row, 16)?;
        let household_scope_id = optional_uuid(row, 17)?;
        let user_scope_id = optional_uuid(row, 18)?;
        let robot_scope_id = optional_uuid(row, 19)?;
        let task_scope_id = optional_uuid(row, 20)?;
        for scope in [
            organization_scope_id,
            household_scope_id,
            user_scope_id,
            robot_scope_id,
            task_scope_id,
        ]
        .into_iter()
        .flatten()
        {
            scope_id(scope)?;
        }
        Ok(Self {
            belief_id,
            history_id,
            revision: row_revision(row, 2)?,
            stable_key_bytes,
            stable_key_sha256,
            expected_input_bytes: row_bytes(row, 5)?,
            expected_input_sha256: row_digest(row, 6)?,
            expected_output_bytes: row_bytes(row, 7)?,
            expected_output_sha256: row_digest(row, 8)?,
            evaluated_at: exact_timestamp(row, 9, 10)?,
            expected_claim_count: row_count(row, 11, 1, MAX_REPLAY_CLAIMS)?,
            expected_edge_count: row_count(row, 12, 0, MAX_REPLAY_EDGES)?,
            expected_validator_count: row_count(row, 13, 0, MAX_REPLAY_VALIDATORS)?,
            subject_entity_id,
            predicate: row
                .try_get(15)
                .map_err(|_| RebuildError::InvalidStoredState)?,
            organization_scope_id,
            household_scope_id,
            user_scope_id,
            robot_scope_id,
            task_scope_id,
            purpose_scope: row
                .try_get(21)
                .map_err(|_| RebuildError::InvalidStoredState)?,
            scope_from: optional_timestamp_parts(row, 22, 23)?,
            scope_until: optional_timestamp_parts(row, 24, 25)?,
            visibility_groups: row
                .try_get(26)
                .map_err(|_| RebuildError::InvalidStoredState)?,
            privacy_class: row
                .try_get(27)
                .map_err(|_| RebuildError::InvalidStoredState)?,
            projection_profile: row
                .try_get(28)
                .map_err(|_| RebuildError::InvalidStoredState)?,
            preflight_mismatch,
        })
    }

    fn stored_mismatch_revision(&self) -> Result<ImmutableRevision, RebuildError> {
        ImmutableRevision::stored_mismatch(
            self.belief_id,
            self.history_id,
            self.revision,
            self.stable_key_bytes.clone(),
            self.stable_key_sha256,
            self.expected_input_bytes.clone(),
            self.expected_input_sha256,
            self.expected_output_bytes.clone(),
            self.expected_output_sha256,
        )
    }

    fn target(&self, request: &RebuildRequest) -> Result<StarterProjectionTarget, RebuildError> {
        let profile = StarterProfile::from_name(&self.projection_profile)
            .ok_or(RebuildError::InvalidStoredState)?;
        if self.predicate != profile.predicate()
            || self.purpose_scope.len() != 1
            || self.purpose_scope.first().map(String::as_str) != Some(request.context().purpose())
        {
            return Err(RebuildError::InvalidStoredState);
        }
        let tenant_id = scope_id(request.context().tenant_id())?;
        let dimensions = ScopeDimensions::new(
            tenant_id,
            self.organization_scope_id.map(scope_id).transpose()?,
            self.household_scope_id.map(scope_id).transpose()?,
            self.user_scope_id.map(scope_id).transpose()?,
            self.robot_scope_id.map(scope_id).transpose()?,
            self.task_scope_id.map(scope_id).transpose()?,
        );
        let valid_time = match (self.scope_from, self.scope_until) {
            (None, None) => None,
            (Some(start), end) => Some(
                WorldValidInterval::new(
                    exact_timestamp_parts(start)?,
                    end.map(exact_timestamp_parts).transpose()?,
                )
                .map_err(|_| RebuildError::InvalidStoredState)?,
            ),
            (None, Some(_)) => return Err(RebuildError::InvalidStoredState),
        };
        let visibility_groups = self
            .visibility_groups
            .iter()
            .map(|value| {
                ScopeValue::new(value.clone()).map_err(|_| RebuildError::InvalidStoredState)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let scope = ClaimScope::new(
            site_id(request.context().site_id())?,
            dimensions,
            ScopeValue::new(request.context().purpose().to_owned())
                .map_err(|_| RebuildError::InvalidStoredState)?,
            valid_time,
            visibility_groups,
            privacy_class(&self.privacy_class)?,
        )
        .map_err(|_| RebuildError::InvalidStoredState)?;
        Ok(StarterProjectionTarget::new(
            entity_id(self.subject_entity_id)?,
            Predicate::new(self.predicate.clone()).map_err(|_| RebuildError::InvalidStoredState)?,
            scope,
            profile,
            self.evaluated_at,
        ))
    }
}

fn current_from_row(row: &Row) -> Result<CurrentProjection, RebuildError> {
    CurrentProjection::new(
        row_uuid(row, 0)?,
        row_uuid(row, 1)?,
        row_revision(row, 2)?,
        row_bytes(row, 3)?,
        row_digest(row, 4)?,
        row_bytes(row, 5)?,
        row_digest(row, 6)?,
    )
}

fn validator_from_row(row: &Row) -> Result<BoundValidatorResult, RebuildError> {
    let kind = validator_kind(
        row.try_get(0)
            .map_err(|_| RebuildError::InvalidStoredState)?,
    )?;
    let target_bytes = row_bytes(row, 1)?;
    let target_sha256 = row_digest(row, 2)?;
    let target_kind: &str = row
        .try_get(3)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let first = claim_id(row_uuid(row, 4)?)?;
    let second = row
        .try_get::<_, Option<Uuid>>(5)
        .map_err(|_| RebuildError::InvalidStoredState)?
        .map(claim_id)
        .transpose()?;
    let relation = row
        .try_get::<_, Option<Uuid>>(6)
        .map_err(|_| RebuildError::InvalidStoredState)?
        .map(edge_id)
        .transpose()?;
    let evaluated_at = exact_timestamp(row, 7, 8)?;
    let contract_version: i16 = row
        .try_get(9)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let version: &str = row
        .try_get(10)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let verdict = validator_verdict(
        row.try_get(11)
            .map_err(|_| RebuildError::InvalidStoredState)?,
    )?;
    let reasons = row
        .try_get::<_, Vec<String>>(12)
        .map_err(|_| RebuildError::InvalidStoredState)?
        .into_iter()
        .map(|value| reason_code(&value))
        .collect::<Result<Vec<_>, _>>()?;
    let canonical_result = row_bytes(row, 13)?;
    let canonical_result_sha256 = row_digest(row, 14)?;
    let expected_input_sha256 = row_digest(row, 15)?;

    let target = match (target_kind, second) {
        ("CLAIM", None) if relation.is_none() => ValidationTarget::claim(first),
        ("CLAIM_PAIR", Some(second)) => ValidationTarget::claim_pair(first, second, relation)
            .map_err(|_| RebuildError::InvalidStoredState)?,
        _ => return Err(RebuildError::InvalidStoredState),
    };
    let result = ValidatorResult::new(kind, verdict, reasons)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let bound = BoundValidatorResult::new(target, evaluated_at, result);
    let canonical_result_digest: [u8; 32] = Sha256::digest(&canonical_result).into();
    if contract_version != 0
        || version != bound.result().validator_version()
        || target.canonical_bytes() != target_bytes
        || Sha256Digest::digest(&target_bytes).into_bytes() != target_sha256
        || bound.result().canonical_snapshot().as_bytes() != canonical_result
        || canonical_result_digest != canonical_result_sha256
        || bound.input_hash().into_bytes() != expected_input_sha256
    {
        return Err(RebuildError::InvalidStoredState);
    }
    Ok(bound)
}

fn validator_kind(value: &str) -> Result<ValidatorKind, RebuildError> {
    match value {
        "SCHEMA" => Ok(ValidatorKind::Schema),
        "SIGNATURE" => Ok(ValidatorKind::Signature),
        "SOURCE_REGISTRATION" => Ok(ValidatorKind::SourceRegistration),
        "EXPIRY" => Ok(ValidatorKind::Expiry),
        "EXACT_CONTRADICTION" => Ok(ValidatorKind::ExactContradiction),
        "SIMPLE_TEMPORAL" => Ok(ValidatorKind::SimpleTemporal),
        _ => Err(RebuildError::InvalidStoredState),
    }
}

fn validator_verdict(value: &str) -> Result<ValidatorVerdict, RebuildError> {
    match value {
        "SUPPORT" => Ok(ValidatorVerdict::Support),
        "CONTRADICT" => Ok(ValidatorVerdict::Contradict),
        "UNKNOWN" => Ok(ValidatorVerdict::Unknown),
        _ => Err(RebuildError::InvalidStoredState),
    }
}

fn reason_code(value: &str) -> Result<ReasonCode, RebuildError> {
    ReasonCode::ALL
        .into_iter()
        .find(|reason| reason.as_str() == value)
        .ok_or(RebuildError::InvalidStoredState)
}

fn exact_timestamp(
    row: &Row,
    seconds_index: usize,
    nanos_index: usize,
) -> Result<ExactTimestamp, RebuildError> {
    let seconds = row
        .try_get::<_, i64>(seconds_index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let nanos = row
        .try_get::<_, i32>(nanos_index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let nanos = u32::try_from(nanos).map_err(|_| RebuildError::InvalidStoredState)?;
    ExactTimestamp::new(seconds, nanos).map_err(|_| RebuildError::InvalidStoredState)
}

fn exact_timestamp_parts(value: (i64, i32)) -> Result<ExactTimestamp, RebuildError> {
    let nanos = u32::try_from(value.1).map_err(|_| RebuildError::InvalidStoredState)?;
    ExactTimestamp::new(value.0, nanos).map_err(|_| RebuildError::InvalidStoredState)
}

fn optional_timestamp_parts(
    row: &Row,
    seconds_index: usize,
    nanos_index: usize,
) -> Result<Option<(i64, i32)>, RebuildError> {
    let seconds = row
        .try_get::<_, Option<i64>>(seconds_index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let nanos = row
        .try_get::<_, Option<i32>>(nanos_index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    match (seconds, nanos) {
        (None, None) => Ok(None),
        (Some(seconds), Some(nanos)) => Ok(Some((seconds, nanos))),
        _ => Err(RebuildError::InvalidStoredState),
    }
}

fn row_uuid(row: &Row, index: usize) -> Result<Uuid, RebuildError> {
    row.try_get(index)
        .map_err(|_| RebuildError::InvalidStoredState)
}

fn optional_uuid(row: &Row, index: usize) -> Result<Option<Uuid>, RebuildError> {
    row.try_get(index)
        .map_err(|_| RebuildError::InvalidStoredState)
}

fn row_revision(row: &Row, index: usize) -> Result<u64, RebuildError> {
    let value = row
        .try_get::<_, i64>(index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    u64::try_from(value).map_err(|_| RebuildError::InvalidStoredState)
}

fn row_count(
    row: &Row,
    index: usize,
    minimum: usize,
    maximum: usize,
) -> Result<usize, RebuildError> {
    let value = row
        .try_get::<_, i32>(index)
        .map_err(|_| RebuildError::InvalidStoredState)?;
    let value = usize::try_from(value).map_err(|_| RebuildError::InvalidStoredState)?;
    if value < minimum || value > maximum {
        Err(RebuildError::InvalidStoredState)
    } else {
        Ok(value)
    }
}

fn row_bytes(row: &Row, index: usize) -> Result<Vec<u8>, RebuildError> {
    row.try_get(index)
        .map_err(|_| RebuildError::InvalidStoredState)
}

fn row_digest(row: &Row, index: usize) -> Result<[u8; 32], RebuildError> {
    row_bytes(row, index)?
        .try_into()
        .map_err(|_| RebuildError::InvalidStoredState)
}

fn claim_id(value: Uuid) -> Result<ClaimId, RebuildError> {
    ClaimId::from_bytes(*value.as_bytes()).map_err(|_| RebuildError::InvalidStoredState)
}

fn edge_id(value: Uuid) -> Result<EdgeId, RebuildError> {
    EdgeId::from_bytes(*value.as_bytes()).map_err(|_| RebuildError::InvalidStoredState)
}

fn entity_id(value: Uuid) -> Result<EntityId, RebuildError> {
    EntityId::from_bytes(*value.as_bytes()).map_err(|_| RebuildError::InvalidStoredState)
}

fn scope_id(value: Uuid) -> Result<ScopeId, RebuildError> {
    ScopeId::from_bytes(*value.as_bytes()).map_err(|_| RebuildError::InvalidStoredState)
}

fn site_id(value: Uuid) -> Result<SiteId, RebuildError> {
    SiteId::from_bytes(*value.as_bytes()).map_err(|_| RebuildError::InvalidStoredState)
}

fn privacy_class(value: &str) -> Result<PrivacyClass, RebuildError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(RebuildError::InvalidStoredState),
    }
}

#[cfg(test)]
mod rebuild_failure_tests {
    use super::*;

    #[test]
    fn only_safely_attributable_revision_failures_become_signed_divergence() {
        assert!(is_reportable_stored_failure(
            RebuildError::InvalidStoredState
        ));
        assert!(is_reportable_stored_failure(RebuildError::Projection));
        for terminal in [
            RebuildError::InvalidRequest,
            RebuildError::InputLimitExceeded,
            RebuildError::ImmutableInputUnavailable,
            RebuildError::Database,
            RebuildError::Signing,
            RebuildError::InvalidSignature,
        ] {
            assert!(!is_reportable_stored_failure(terminal));
        }
    }
}
