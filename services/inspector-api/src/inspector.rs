use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::extract::{OriginalUri, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine as _;
use chrono::{DateTime, SecondsFormat, Utc};
use engram_core::claim::{Claim, ExactTimestamp, ScalarValue};
use engram_hub::claims::{
    canonical_claim_from_row, canonical_v1_lineage_from_row, CanonicalV1LineageEntry,
    CANONICAL_CLAIM_SELECT_COLUMNS, CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_postgres::{IsolationLevel, Row, Transaction};
use uuid::Uuid;

use crate::event_evidence::{constant_time_eq, valid_local_capability};
use crate::ownership::{OwnershipStore, OwnershipStoreError};

pub(crate) const MEMORY_CAPABILITY_HEADER: &str = "x-engram-memory-capability";
const CONTRACT_VERSION: &str = "engram.inspector-lineage/draft-v1";
const ACCESS_PROFILE: &str = "engram.local-memory-inspector-capability/v1";
const CAPABILITY_HASH_CONTEXT: &str = "engram.local-memory-inspector.read-capability.v1";
const MAX_RAW_QUERY_BYTES: usize = 4_096;
const MAX_CLAIMS: i64 = 256;
const MAX_LINEAGE_EDGES: i64 = 1_024;
const MAX_BELIEF_REVISIONS: i64 = 128;
const MAX_ENTITY_LINKS: i64 = 256;
const MAX_VALIDATOR_RUNS: i64 = 4_096;
const MAX_HISTORY_CLAIM_LINKS: i64 = MAX_BELIEF_REVISIONS * MAX_CLAIMS;
const MAX_HISTORY_EDGE_LINKS: i64 = MAX_BELIEF_REVISIONS * MAX_LINEAGE_EDGES;

type ReadFuture<'a> = Pin<
    Box<dyn Future<Output = Result<Option<InspectorEnvelope>, InspectorReadError>> + Send + 'a>,
>;

pub(crate) trait InspectorData: Send + Sync {
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_>;
}

#[derive(Clone)]
pub(crate) struct PostgresInspectorData {
    ownership: Arc<OwnershipStore>,
}

impl PostgresInspectorData {
    #[must_use]
    pub(crate) const fn new(ownership: Arc<OwnershipStore>) -> Self {
        Self { ownership }
    }

    async fn read_inner(
        &self,
        request: InspectorRequest,
    ) -> Result<Option<InspectorEnvelope>, InspectorReadError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let envelope = read_scoped(&transaction, &request).await?;
        transaction
            .commit()
            .await
            .map_err(|_| InspectorReadError::Database)?;
        Ok(envelope.map(|value| value.for_request(request)))
    }
}

impl InspectorData for PostgresInspectorData {
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_> {
        Box::pin(async move { self.read_inner(request).await })
    }
}

#[derive(Clone)]
pub(crate) struct InspectorHttpState {
    data: Option<Arc<dyn InspectorData>>,
    capability_hash: Option<[u8; 32]>,
}

impl InspectorHttpState {
    pub(crate) fn disabled() -> Self {
        Self {
            data: None,
            capability_hash: None,
        }
    }

    pub(crate) fn enabled(
        capability: &str,
        data: Arc<dyn InspectorData>,
    ) -> Result<Self, &'static str> {
        if !valid_local_capability(capability) {
            return Err("memory Inspector capability must be 32 to 256 printable ASCII bytes");
        }
        Ok(Self {
            data: Some(data),
            capability_hash: Some(blake3::derive_key(
                CAPABILITY_HASH_CONTEXT,
                capability.as_bytes(),
            )),
        })
    }

    fn authorize(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && self.capability_hash.is_some_and(|expected| {
                constant_time_eq(
                    &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                    &expected,
                )
            })
    }
}

pub(crate) fn router(state: InspectorHttpState) -> Router {
    Router::new()
        .route("/v1/entities/{id}", get(get_entity))
        .route("/v1/claims/{id}", get(get_claim))
        .route("/v1/beliefs/{id}", get(get_belief))
        .with_state(state)
}

async fn get_entity(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Entity).await
}

async fn get_claim(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Claim).await
}

async fn get_belief(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    get_resource(state, headers, uri, FocusKind::Belief).await
}

async fn get_resource(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: axum::http::Uri,
    kind: FocusKind,
) -> Result<Json<InspectorEnvelope>, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    let data = state.data.ok_or_else(InspectorHttpError::not_configured)?;
    if uri
        .query()
        .is_some_and(|query| query.len() > MAX_RAW_QUERY_BYTES)
    {
        return Err(InspectorHttpError::invalid());
    }
    let id = parse_path_id(uri.path(), kind)?;
    let Query(query) = Query::<InspectorQueryInput>::try_from_uri(&uri)
        .map_err(|_| InspectorHttpError::invalid())?;
    let request = InspectorRequest {
        focus: Focus { kind, id },
        query: InspectorQuery {
            world_at: query
                .world_at
                .as_deref()
                .map(parse_exact_time)
                .transpose()?,
            recorded_as_of: query
                .recorded_as_of
                .as_deref()
                .map(parse_exact_time)
                .transpose()?,
        },
    };
    data.read(request)
        .await
        .map_err(InspectorHttpError::from_read)?
        .map(Json)
        .ok_or_else(InspectorHttpError::not_found)
}

fn one_capability(headers: &HeaderMap) -> Result<&str, InspectorHttpError> {
    let mut values = headers.get_all(MEMORY_CAPABILITY_HEADER).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(InspectorHttpError::access_denied)?;
    if values.next().is_some() {
        return Err(InspectorHttpError::access_denied());
    }
    Ok(capability)
}

fn parse_path_id(path: &str, kind: FocusKind) -> Result<Uuid, InspectorHttpError> {
    let prefix = match kind {
        FocusKind::Entity => "/v1/entities/",
        FocusKind::Claim => "/v1/claims/",
        FocusKind::Belief => "/v1/beliefs/",
    };
    let value = path
        .strip_prefix(prefix)
        .filter(|value| !value.is_empty() && !value.contains('/'))
        .ok_or_else(InspectorHttpError::invalid)?;
    let id = Uuid::parse_str(value).map_err(|_| InspectorHttpError::invalid())?;
    if id.get_version_num() != 7 || id.hyphenated().to_string() != value {
        return Err(InspectorHttpError::invalid());
    }
    Ok(id)
}

fn parse_exact_time(value: &str) -> Result<ExactTime, InspectorHttpError> {
    let parsed = DateTime::parse_from_rfc3339(value)
        .map_err(|_| InspectorHttpError::invalid())?
        .with_timezone(&Utc);
    engram_core::claim::ExactTimestamp::new(parsed.timestamp(), parsed.timestamp_subsec_nanos())
        .map_err(|_| InspectorHttpError::invalid())?;
    Ok(ExactTime {
        seconds: parsed.timestamp().to_string(),
        nanos: parsed.timestamp_subsec_nanos(),
        rfc3339: parsed.to_rfc3339_opts(SecondsFormat::Nanos, true),
    })
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum FocusKind {
    Entity,
    Claim,
    Belief,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Focus {
    kind: FocusKind,
    id: Uuid,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExactTime {
    seconds: String,
    nanos: u32,
    rfc3339: String,
}

impl ExactTime {
    fn parts(&self) -> Result<(i64, i32), InspectorReadError> {
        let seconds = self
            .seconds
            .parse()
            .map_err(|_| InspectorReadError::InvalidStoredState)?;
        let nanos =
            i32::try_from(self.nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        Ok((seconds, nanos))
    }

    fn from_parts(seconds: i64, nanos: i32) -> Result<Self, InspectorReadError> {
        let nanos = u32::try_from(nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        ExactTimestamp::new(seconds, nanos).map_err(|_| InspectorReadError::InvalidStoredState)?;
        let time = DateTime::<Utc>::from_timestamp(seconds, nanos)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        Ok(Self {
            seconds: seconds.to_string(),
            nanos,
            rfc3339: time.to_rfc3339_opts(SecondsFormat::Nanos, true),
        })
    }

    fn from_database(value: DateTime<Utc>) -> Result<Self, InspectorReadError> {
        Self::from_parts(
            value.timestamp(),
            i32::try_from(value.timestamp_subsec_nanos())
                .map_err(|_| InspectorReadError::InvalidStoredState)?,
        )
    }

    fn database_projection(&self) -> Result<DateTime<Utc>, InspectorReadError> {
        let (seconds, nanos) = self.parts()?;
        DateTime::<Utc>::from_timestamp(
            seconds,
            u32::try_from(nanos).map_err(|_| InspectorReadError::InvalidStoredState)?,
        )
        .ok_or(InspectorReadError::InvalidStoredState)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InspectorQuery {
    world_at: Option<ExactTime>,
    recorded_as_of: Option<ExactTime>,
}

#[derive(Clone, Debug)]
pub(crate) struct InspectorRequest {
    focus: Focus,
    query: InspectorQuery,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectorQueryInput {
    world_at: Option<String>,
    recorded_as_of: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InspectorEnvelope {
    contract_version: String,
    authority_evaluated: bool,
    access_profile: String,
    record_time_basis: String,
    focus: Focus,
    query: InspectorQuery,
    entity: EntityDto,
    claims: Vec<ClaimDto>,
    belief: Option<BeliefDto>,
    belief_history: Vec<BeliefHistoryDto>,
    conflicts: Vec<ConflictDto>,
    corrections: Vec<CorrectionDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityDto {
    entity_id: Uuid,
    projection_record_time_evaluated: bool,
    entity_type: Option<String>,
    status: Option<String>,
    canonical_name: Option<String>,
    display_name: Option<String>,
    created_at: ExactTime,
    retired_at: Option<ExactTime>,
    privacy_scope: Vec<String>,
    purpose_scope: Vec<String>,
    privacy_class: Option<String>,
    aliases: Vec<EntityAliasDto>,
    identity_hypotheses: Vec<IdentityHypothesisDto>,
    merge_split_lineage: Vec<EntityLineageDto>,
}

impl EntityDto {
    fn apply_record_time_cut(&mut self, has_record_cut: bool) {
        self.projection_record_time_evaluated = !has_record_cut;
        if has_record_cut {
            self.entity_type = None;
            self.status = None;
            self.canonical_name = None;
            self.display_name = None;
            self.retired_at = None;
            self.privacy_class = None;
            self.privacy_scope.clear();
            self.purpose_scope.clear();
            self.aliases.clear();
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityAliasDto {
    alias_id: Uuid,
    kind: String,
    value: String,
    valid_from: ExactTime,
    valid_until: Option<ExactTime>,
    source_event_id: Uuid,
    version: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityHypothesisDto {
    hypothesis_id: Uuid,
    status: String,
    recorded_at: ExactTime,
    candidates: Vec<IdentityCandidateDto>,
    evidence_refs: Vec<EvidenceRefDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityCandidateDto {
    kind: String,
    entity_id: Option<Uuid>,
    probability: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityLineageDto {
    kind: String,
    operation_id: Uuid,
    event_id: Uuid,
    recorded_at: ExactTime,
    related_entity_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimeIntervalDto {
    start: ExactTime,
    end: Option<ExactTime>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScopeDto {
    tenant_id: Uuid,
    site_id: Uuid,
    organization_scope_id: Option<Uuid>,
    household_scope_id: Option<Uuid>,
    user_scope_id: Option<Uuid>,
    robot_scope_id: Option<Uuid>,
    task_scope_id: Option<Uuid>,
    purpose: String,
    visibility_groups: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisplayValueDto {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    probability: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VersionsDto {
    contract: String,
    proposer: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimEdgeDto {
    edge_id: Uuid,
    edge_type: String,
    direction: String,
    related_claim_id: Option<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EvidenceRefDto {
    event_id: Uuid,
    reference_ordinal: u32,
    evidence_id: Uuid,
    label: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimDto {
    claim_id: Uuid,
    subject_entity_id: Uuid,
    predicate: String,
    object: DisplayValueDto,
    valid_time: TimeIntervalDto,
    recorded_at: ExactTime,
    source_event_id: Uuid,
    proposed_by_actor_id: Uuid,
    initial_confidence: f64,
    status: String,
    relationship_to_belief: String,
    scope: ScopeDto,
    privacy_class: String,
    versions: VersionsDto,
    edges: Vec<ClaimEdgeDto>,
    evidence_refs: Vec<EvidenceRefDto>,
    validator_runs: Vec<ClaimValidatorRunDto>,
    affected_belief_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimValidatorRunDto {
    validator_kind: String,
    validation_target_kind: String,
    contract_version: u16,
    validator_version: String,
    verdict: String,
    reason_codes: Vec<String>,
    evaluated_at: ExactTime,
    other_target_claim_id: Option<Uuid>,
    relation_edge_id: Option<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefVersionsDto {
    projection: String,
    adjudicator: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefDto {
    belief_id: Uuid,
    projection_revision: String,
    subject_entity_id: Uuid,
    predicate: String,
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    versions: BeliefVersionsDto,
    scope: ScopeDto,
    privacy_class: String,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    claim_edge_ids: Vec<Uuid>,
    independent_evidence_count: u32,
    dominant_evidence_roots: Vec<Uuid>,
    evidence_refs: Vec<EvidenceRefDto>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BeliefHistoryDto {
    belief_history_id: Uuid,
    projection_revision: String,
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    recorded_at: ExactTime,
    versions: BeliefVersionsDto,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    validator_runs: Vec<ValidatorRunDto>,
    change_reason_codes: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ValidatorRunDto {
    validator_kind: String,
    contract_version: u16,
    validator_version: String,
    verdict: String,
    reason_codes: Vec<String>,
    validation_target_sha256: String,
    canonical_result_sha256: String,
    validator_input_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConflictDto {
    belief_id: Uuid,
    status: String,
    summary: String,
    alternative_values: Vec<DisplayValueDto>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CorrectionDto {
    correction_event_id: Uuid,
    target_claim_id: Uuid,
    new_claim_id: Uuid,
    corrects_edge_id: Uuid,
    evidence_edge_id: Option<Uuid>,
    actor_id: Uuid,
    accepted_at: ExactTime,
    propagation_state: String,
}

impl InspectorEnvelope {
    fn for_request(mut self, request: InspectorRequest) -> Self {
        CONTRACT_VERSION.clone_into(&mut self.contract_version);
        self.authority_evaluated = false;
        ACCESS_PROFILE.clone_into(&mut self.access_profile);
        "DATABASE_PRE_COMMIT_RECORDER_STAMP".clone_into(&mut self.record_time_basis);
        self.entity
            .apply_record_time_cut(request.query.recorded_as_of.is_some());
        self.focus = request.focus;
        self.query = request.query;
        self
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one transaction assembles one complete Inspector envelope"
)]
async fn read_scoped(
    transaction: &Transaction<'_>,
    request: &InspectorRequest,
) -> Result<Option<InspectorEnvelope>, InspectorReadError> {
    let mut focal_claim = None;
    let mut belief_rows = Vec::new();
    let entity_id = match request.focus.kind {
        FocusKind::Entity => request.focus.id,
        FocusKind::Claim => {
            let focal_query = InspectorQuery {
                world_at: None,
                recorded_as_of: request.query.recorded_as_of.clone(),
            };
            let claims = load_claims_by_ids(transaction, &[request.focus.id], &focal_query).await?;
            let Some(claim) = claims.into_iter().next() else {
                return Ok(None);
            };
            let subject = uuid_from_bytes(claim.proposition().subject().into_bytes());
            focal_claim = Some(claim);
            subject
        }
        FocusKind::Belief => {
            belief_rows = load_belief_rows(
                transaction,
                BeliefLookup::Belief(request.focus.id),
                &request.query,
            )
            .await?;
            let Some(latest) = belief_rows.last() else {
                return Ok(None);
            };
            latest.subject_entity_id
        }
    };
    let Some(entity) = load_entity(transaction, entity_id, &request.query).await? else {
        return Ok(None);
    };

    if belief_rows.is_empty() {
        belief_rows = load_belief_rows(
            transaction,
            match focal_claim.as_ref() {
                Some(claim) => BeliefLookup::Claim(uuid_from_bytes(claim.claim_id().into_bytes())),
                None => BeliefLookup::Entity(entity_id),
            },
            &request.query,
        )
        .await?;
    }
    require_unambiguous_belief(&belief_rows)?;
    let selected_belief = belief_rows.last();
    let belief_links_by_history = load_belief_links_for_rows(transaction, &belief_rows).await?;
    let belief_links = selected_belief
        .map(|row| {
            belief_links_by_history
                .get(&row.belief_history_id)
                .cloned()
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .transpose()?
        .unwrap_or_default();

    let mut claim_ids = BTreeSet::new();
    if let Some(claim) = focal_claim.as_ref() {
        claim_ids.insert(uuid_from_bytes(claim.claim_id().into_bytes()));
    }
    claim_ids.extend(belief_links.replay_claim_ids.iter().copied());
    let claim_query = claim_query_for_focus(request.focus.kind, &request.query);
    let mut claims = if request.focus.kind == FocusKind::Entity {
        load_claims_for_subject(transaction, entity_id, &request.query).await?
    } else if claim_ids.is_empty() {
        Vec::new()
    } else {
        load_claims_by_ids(
            transaction,
            &claim_ids.iter().copied().collect::<Vec<_>>(),
            &claim_query,
        )
        .await?
    };

    let mut lineage = load_lineage(transaction, &claims, &request.query).await?;
    if request.focus.kind == FocusKind::Claim {
        for entry in &lineage {
            if let CanonicalV1LineageEntry::Claim(relation) = entry {
                claim_ids.insert(uuid_from_bytes(relation.source_claim_id().into_bytes()));
                claim_ids.insert(uuid_from_bytes(relation.target_claim_id().into_bytes()));
            }
        }
        claims = load_claims_by_ids(
            transaction,
            &claim_ids.iter().copied().collect::<Vec<_>>(),
            &claim_query,
        )
        .await?;
        lineage = load_lineage(transaction, &claims, &request.query).await?;
    }

    let event_refs = load_event_references(transaction, &claims, &lineage).await?;
    let validator_runs = match selected_belief {
        Some(row) => load_claim_validator_runs(transaction, row, &claims).await?,
        None => BTreeMap::new(),
    };
    let belief_ids_by_claim = load_affected_beliefs(transaction, &claims, &request.query).await?;
    let selected_belief_id = selected_belief.map(|row| row.belief_id);
    let claim_dtos = claims
        .iter()
        .map(|claim| {
            claim_dto(
                claim,
                &lineage,
                &event_refs,
                selected_belief_id,
                &belief_links,
                &validator_runs,
                &belief_ids_by_claim,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    let (belief, belief_history, conflicts) = match selected_belief {
        Some(row) => belief_dtos(
            row,
            &belief_rows,
            &belief_links_by_history,
            &event_refs,
            &request.query,
        )?,
        None => (None, Vec::new(), Vec::new()),
    };
    if !focus_has_resource(request.focus.kind, belief.is_some()) {
        return Ok(None);
    }
    let claim_id_values = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    let corrections =
        load_corrections(transaction, &claim_id_values, &request.query, &belief_links).await?;
    Ok(Some(InspectorEnvelope {
        contract_version: CONTRACT_VERSION.to_owned(),
        authority_evaluated: false,
        access_profile: ACCESS_PROFILE.to_owned(),
        record_time_basis: "DATABASE_PRE_COMMIT_RECORDER_STAMP".to_owned(),
        focus: request.focus.clone(),
        query: request.query.clone(),
        entity,
        claims: claim_dtos,
        belief,
        belief_history,
        conflicts,
        corrections,
    }))
}

fn claim_query_for_focus(kind: FocusKind, query: &InspectorQuery) -> InspectorQuery {
    if kind == FocusKind::Claim {
        InspectorQuery {
            world_at: None,
            recorded_as_of: query.recorded_as_of.clone(),
        }
    } else {
        query.clone()
    }
}

async fn load_entity(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Option<EntityDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let row = transaction
        .query_opt(
            "SELECT entity_id, entity_type, status::text AS status,
                    canonical_name, display_name, created_at, retired_at,
                    privacy_scope, purpose_scope
             FROM engram.entities
             WHERE tenant_id = engram.current_tenant_id()
               AND site_id = engram.current_site_id()
               AND entity_id = $1
               AND ($2::timestamptz IS NULL OR created_at <= $2)",
            &[&entity_id, &recorded_as_of],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    let Some(row) = row else { return Ok(None) };
    let stored_id: Uuid = row.get("entity_id");
    let privacy_scope: Vec<String> = row.get("privacy_scope");
    let purpose_scope: Vec<String> = row.get("purpose_scope");
    if stored_id.get_version_num() != 7 || privacy_scope.is_empty() || purpose_scope.is_empty() {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let entity_type = nonempty(row.get("entity_type"))?;
    let status = nonempty(row.get("status"))?;
    let mut entity = EntityDto {
        entity_id: stored_id,
        projection_record_time_evaluated: true,
        entity_type: Some(entity_type),
        status: Some(status),
        canonical_name: row.get("canonical_name"),
        display_name: row.get("display_name"),
        created_at: ExactTime::from_database(row.get("created_at"))?,
        retired_at: row
            .get::<_, Option<DateTime<Utc>>>("retired_at")
            .map(ExactTime::from_database)
            .transpose()?,
        privacy_class: None,
        privacy_scope,
        purpose_scope,
        aliases: if query.recorded_as_of.is_none() {
            load_aliases(transaction, stored_id, query).await?
        } else {
            Vec::new()
        },
        identity_hypotheses: load_identity_hypotheses(transaction, stored_id, query).await?,
        merge_split_lineage: load_entity_lineage(transaction, stored_id, query).await?,
    };
    entity.apply_record_time_cut(query.recorded_as_of.is_some());
    Ok(Some(entity))
}

fn map_ownership_error(error: OwnershipStoreError) -> InspectorReadError {
    match error {
        OwnershipStoreError::Database => InspectorReadError::Database,
        OwnershipStoreError::InvalidStoredState | OwnershipStoreError::Projection => {
            InspectorReadError::InvalidStoredState
        }
    }
}

fn nonempty(value: String) -> Result<String, InspectorReadError> {
    if value.trim().is_empty() || value.contains('\0') {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(value)
    }
}

const fn uuid_from_bytes(bytes: [u8; 16]) -> Uuid {
    Uuid::from_bytes(bytes)
}

async fn load_aliases(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<EntityAliasDto>, InspectorReadError> {
    let world_at = query
        .world_at
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let rows = transaction
        .query(
            "SELECT alias_id, alias_kind, alias_value, lower(valid_time) AS valid_from,
                    upper(valid_time) AS valid_until, source_event_id, version
             FROM engram.entity_aliases AS alias
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = alias.tenant_id
              AND admission.site_id = alias.site_id
              AND admission.event_id = alias.source_event_id
             WHERE alias.tenant_id = engram.current_tenant_id()
               AND alias.site_id = engram.current_site_id()
               AND alias.entity_id = $1
               AND ($2::timestamptz IS NULL OR alias.valid_time @> $2::timestamptz)
               AND ($3::bigint IS NULL OR
                    (admission.recorded_at_seconds, admission.recorded_at_nanos) <= ($3, $4))
             ORDER BY alias.alias_id
             LIMIT $5",
            &[
                &entity_id,
                &world_at,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_ENTITY_LINKS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    rows.iter()
        .map(|row| {
            let alias_id: Uuid = row.get("alias_id");
            let source_event_id: Uuid = row.get("source_event_id");
            let version: i32 = row.get("version");
            if alias_id.get_version_num() != 7 || source_event_id.get_version_num() != 7 {
                return Err(InspectorReadError::InvalidStoredState);
            }
            Ok(EntityAliasDto {
                alias_id,
                kind: nonempty(row.get("alias_kind"))?,
                value: nonempty(row.get("alias_value"))?,
                valid_from: ExactTime::from_database(row.get("valid_from"))?,
                valid_until: row
                    .get::<_, Option<DateTime<Utc>>>("valid_until")
                    .map(ExactTime::from_database)
                    .transpose()?,
                source_event_id,
                version: u32::try_from(version)
                    .map_err(|_| InspectorReadError::InvalidStoredState)?,
            })
        })
        .collect()
}

#[allow(
    clippy::too_many_lines,
    reason = "header, candidates, and evidence are one bounded identity read"
)]
async fn load_identity_hypotheses(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<IdentityHypothesisDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT hypothesis.hypothesis_id, hypothesis.status,
                    hypothesis.recorded_at, candidate.candidate_entity_id,
                    candidate.new_entity, candidate.probability
             FROM engram.identity_hypotheses AS hypothesis
             JOIN engram.identity_hypothesis_candidates AS candidate
               ON candidate.tenant_id = hypothesis.tenant_id
              AND candidate.site_id = hypothesis.site_id
              AND candidate.hypothesis_id = hypothesis.hypothesis_id
             WHERE hypothesis.tenant_id = engram.current_tenant_id()
               AND hypothesis.site_id = engram.current_site_id()
               AND hypothesis.observed_entity_id = $1
               AND ($2::timestamptz IS NULL OR hypothesis.recorded_at <= $2)
             ORDER BY hypothesis.hypothesis_id, candidate.candidate_id
             LIMIT $3",
            &[&entity_id, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    let mut grouped = BTreeMap::<Uuid, IdentityHypothesisDto>::new();
    for row in rows {
        let hypothesis_id: Uuid = row.get("hypothesis_id");
        let candidate_entity_id: Option<Uuid> = row.get("candidate_entity_id");
        let new_entity: bool = row.get("new_entity");
        if hypothesis_id.get_version_num() != 7
            || candidate_entity_id.is_some_and(|id| id.get_version_num() != 7)
            || candidate_entity_id.is_some() == new_entity
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let probability: f64 = row.get("probability");
        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let recorded_at = ExactTime::from_database(row.get("recorded_at"))?;
        let entry = grouped
            .entry(hypothesis_id)
            .or_insert_with(|| IdentityHypothesisDto {
                hypothesis_id,
                status: row.get("status"),
                recorded_at,
                candidates: Vec::new(),
                evidence_refs: Vec::new(),
            });
        entry.candidates.push(IdentityCandidateDto {
            kind: if new_entity { "NEW_ENTITY" } else { "ENTITY" }.to_owned(),
            entity_id: candidate_entity_id,
            probability,
        });
    }
    let hypothesis_ids = grouped.keys().copied().collect::<Vec<_>>();
    if !hypothesis_ids.is_empty() {
        let refs = transaction
            .query(
                "SELECT hypothesis.hypothesis_id, reference.event_id,
                        reference.reference_ordinal, reference.evidence_id,
                        catalog.evidence_kind::text AS label
                 FROM engram.identity_hypotheses AS hypothesis
                 JOIN engram.identity_hypothesis_evidence_segments AS link
                   ON link.tenant_id = hypothesis.tenant_id
                  AND link.site_id = hypothesis.site_id
                  AND link.hypothesis_id = hypothesis.hypothesis_id
                 JOIN engram.evidence_segments AS segment
                   ON segment.tenant_id = link.tenant_id
                  AND segment.site_id = link.site_id
                  AND segment.evidence_segment_id = link.evidence_segment_id
                 JOIN engram.event_mcap_evidence_references AS reference
                   ON reference.tenant_id = hypothesis.tenant_id
                  AND reference.site_id = hypothesis.site_id
                  AND reference.event_id = hypothesis.observation_event_id
                  AND reference.evidence_id = segment.evidence_id
                 JOIN engram.mcap_catalogs AS catalog
                   ON catalog.tenant_id = reference.tenant_id
                  AND catalog.site_id = reference.site_id
                  AND catalog.evidence_id = reference.evidence_id
                 WHERE hypothesis.hypothesis_id = ANY($1)
                 ORDER BY hypothesis.hypothesis_id, reference.reference_ordinal
                 LIMIT $2",
                &[&hypothesis_ids, &(MAX_ENTITY_LINKS + 1)],
            )
            .await
            .map_err(|_| InspectorReadError::Database)?;
        require_bound(&refs, MAX_ENTITY_LINKS)?;
        for row in refs {
            let hypothesis_id: Uuid = row.get("hypothesis_id");
            let Some(hypothesis) = grouped.get_mut(&hypothesis_id) else {
                return Err(InspectorReadError::InvalidStoredState);
            };
            hypothesis.evidence_refs.push(evidence_ref_from_row(&row)?);
        }
    }
    grouped
        .into_values()
        .map(|mut hypothesis| {
            hypothesis.status = nonempty(hypothesis.status)?;
            if hypothesis.candidates.is_empty() {
                return Err(InspectorReadError::InvalidStoredState);
            }
            Ok(hypothesis)
        })
        .collect()
}

async fn load_entity_lineage(
    transaction: &Transaction<'_>,
    entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<EntityLineageDto>, InspectorReadError> {
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT 'MERGE'::text AS kind, merge.merge_id AS operation_id,
                    merge.source_event_id AS event_id, merge.recorded_at,
                    merge.target_entity_id AS primary_entity_id,
                    source.source_entity_id AS related_entity_id
             FROM engram.entity_merges AS merge
             JOIN engram.entity_merge_sources AS source
               ON source.tenant_id = merge.tenant_id
              AND source.site_id = merge.site_id
              AND source.merge_id = merge.merge_id
             WHERE (merge.target_entity_id = $1 OR source.source_entity_id = $1)
               AND ($2::timestamptz IS NULL OR merge.recorded_at <= $2)
             UNION ALL
             SELECT 'SPLIT'::text, split.split_id, split.source_event_id,
                    split.recorded_at, split.source_entity_id,
                    target.target_entity_id
             FROM engram.entity_splits AS split
             JOIN engram.entity_split_targets AS target
               ON target.tenant_id = split.tenant_id
              AND target.site_id = split.site_id
              AND target.split_id = split.split_id
             WHERE (split.source_entity_id = $1 OR target.target_entity_id = $1)
               AND ($2::timestamptz IS NULL OR split.recorded_at <= $2)
             ORDER BY recorded_at, operation_id, related_entity_id
             LIMIT $3",
            &[&entity_id, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    let mut grouped = BTreeMap::<Uuid, EntityLineageDto>::new();
    for row in rows {
        let operation_id: Uuid = row.get("operation_id");
        let event_id: Uuid = row.get("event_id");
        let primary: Uuid = row.get("primary_entity_id");
        let related: Uuid = row.get("related_entity_id");
        if [operation_id, event_id, primary, related]
            .iter()
            .any(|id| id.get_version_num() != 7)
        {
            return Err(InspectorReadError::InvalidStoredState);
        }
        let entry = grouped.entry(operation_id).or_insert(EntityLineageDto {
            kind: nonempty(row.get("kind"))?,
            operation_id,
            event_id,
            recorded_at: ExactTime::from_database(row.get("recorded_at"))?,
            related_entity_ids: Vec::new(),
        });
        for id in [primary, related] {
            if id != entity_id && !entry.related_entity_ids.contains(&id) {
                entry.related_entity_ids.push(id);
            }
        }
    }
    Ok(grouped.into_values().collect())
}

fn require_bound(rows: &[Row], maximum: i64) -> Result<(), InspectorReadError> {
    if i64::try_from(rows.len())
        .ok()
        .is_some_and(|length| length <= maximum)
    {
        Ok(())
    } else {
        Err(InspectorReadError::ResourceLimit)
    }
}

async fn load_claims_for_subject(
    transaction: &Transaction<'_>,
    subject_entity_id: Uuid,
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    load_claims(transaction, ClaimLookup::Subject(subject_entity_id), query).await
}

async fn load_claims_by_ids(
    transaction: &Transaction<'_>,
    claim_ids: &[Uuid],
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    if claim_ids.is_empty() {
        return Ok(Vec::new());
    }
    load_claims(transaction, ClaimLookup::Ids(claim_ids), query).await
}

enum ClaimLookup<'a> {
    Subject(Uuid),
    Ids(&'a [Uuid]),
}

#[allow(
    clippy::too_many_lines,
    reason = "one canonical decoder query supports the two bounded lookup keys"
)]
async fn load_claims(
    transaction: &Transaction<'_>,
    lookup: ClaimLookup<'_>,
    query: &InspectorQuery,
) -> Result<Vec<Claim>, InspectorReadError> {
    let (world_seconds, world_nanos) = query_parts(query.world_at.as_ref())?;
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let parent_visibility = "EXISTS (
            SELECT 1 FROM engram.entities AS subject
            WHERE subject.tenant_id = claims.tenant_id
              AND subject.site_id = claims.site_id
              AND subject.entity_id = claims.subject_entity_id
        ) AND EXISTS (
            SELECT 1 FROM engram.events AS event
            JOIN engram.event_admission_records AS admission
              ON admission.tenant_id = event.tenant_id
             AND admission.site_id = event.site_id
             AND admission.event_id = event.event_id
            WHERE event.tenant_id = claims.tenant_id
              AND event.site_id = claims.site_id
              AND event.event_id = claims.source_event_id
        ) AND EXISTS (
            SELECT 1 FROM engram.actors AS actor
            WHERE actor.tenant_id = claims.tenant_id
              AND actor.site_id = claims.site_id
              AND actor.actor_id = claims.proposed_by_actor_id
        ) AND (
            claims.object_entity_id IS NULL OR EXISTS (
                SELECT 1 FROM engram.entities AS object
                WHERE object.tenant_id = claims.tenant_id
                  AND object.site_id = claims.site_id
                  AND object.entity_id = claims.object_entity_id
            )
        ) AS parents_visible";
    let temporal = "AND ($2::bigint IS NULL OR (
                (claims.valid_from_seconds, claims.valid_from_nanos) <= ($2, $3)
                AND (claims.valid_until_seconds IS NULL OR
                    (claims.valid_until_seconds, claims.valid_until_nanos) > ($2, $3))
            ))
            AND ($4::bigint IS NULL OR
                (claims.recorded_at_seconds, claims.recorded_at_nanos) <= ($4, $5))";
    let (sql, rows) = match lookup {
        ClaimLookup::Subject(subject) => {
            let sql = format!(
                "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, {parent_visibility}
                 FROM engram.claims AS claims
                 WHERE claims.tenant_id = engram.current_tenant_id()
                   AND claims.site_id = engram.current_site_id()
                   AND claims.subject_entity_id = $1
                   {temporal}
                 ORDER BY claims.claim_id
                 LIMIT $6"
            );
            let rows = transaction
                .query(
                    &sql,
                    &[
                        &subject,
                        &world_seconds,
                        &world_nanos,
                        &recorded_seconds,
                        &recorded_nanos,
                        &(MAX_CLAIMS + 1),
                    ],
                )
                .await
                .map_err(|_| InspectorReadError::Database)?;
            (sql, rows)
        }
        ClaimLookup::Ids(ids) => {
            let sql = format!(
                "SELECT {CANONICAL_CLAIM_SELECT_COLUMNS}, {parent_visibility}
                 FROM engram.claims AS claims
                 WHERE claims.tenant_id = engram.current_tenant_id()
                   AND claims.site_id = engram.current_site_id()
                   AND claims.claim_id = ANY($1)
                   {temporal}
                 ORDER BY claims.claim_id
                 LIMIT $6"
            );
            let rows = transaction
                .query(
                    &sql,
                    &[
                        &ids,
                        &world_seconds,
                        &world_nanos,
                        &recorded_seconds,
                        &recorded_nanos,
                        &(MAX_CLAIMS + 1),
                    ],
                )
                .await
                .map_err(|_| InspectorReadError::Database)?;
            (sql, rows)
        }
    };
    drop(sql);
    require_bound(&rows, MAX_CLAIMS)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("parents_visible") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            canonical_claim_from_row(row).map_err(|_| InspectorReadError::InvalidStoredState)
        })
        .collect()
}

async fn load_lineage(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    query: &InspectorQuery,
) -> Result<Vec<CanonicalV1LineageEntry>, InspectorReadError> {
    if claims.is_empty() {
        return Ok(Vec::new());
    }
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let sql = format!(
        "SELECT {CANONICAL_V1_LINEAGE_SELECT_COLUMNS},
                EXISTS (
                    SELECT 1 FROM engram.claims AS source
                    WHERE source.tenant_id = edge.tenant_id
                      AND source.site_id = edge.site_id
                      AND source.claim_id = edge.from_claim_id
                      AND source.claim_contract_version = 1
                )
                AND EXISTS (
                    SELECT 1 FROM engram.events AS source_event
                    JOIN engram.event_admission_records AS source_admission
                      ON source_admission.tenant_id = source_event.tenant_id
                     AND source_admission.site_id = source_event.site_id
                     AND source_admission.event_id = source_event.event_id
                    WHERE source_event.tenant_id = edge.tenant_id
                      AND source_event.site_id = edge.site_id
                      AND source_event.event_id = edge.source_event_id
                )
                AND EXISTS (
                    SELECT 1 FROM engram.actors AS proposer
                    WHERE proposer.tenant_id = edge.tenant_id
                      AND proposer.site_id = edge.site_id
                      AND proposer.actor_id = edge.proposed_by_actor_id
                )
                AND (
                    (edge.to_claim_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM engram.claims AS target
                        WHERE target.tenant_id = edge.tenant_id
                          AND target.site_id = edge.site_id
                          AND target.claim_id = edge.to_claim_id
                          AND target.claim_contract_version = 1
                    )) OR
                    (edge.target_event_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM engram.event_mcap_evidence_references AS reference
                        WHERE reference.tenant_id = edge.tenant_id
                          AND reference.site_id = edge.site_id
                          AND reference.event_id = edge.target_event_id
                          AND reference.reference_ordinal = edge.target_evidence_reference_ordinal
                    ))
                ) AS parents_visible
         FROM engram.claim_edges AS edge
         WHERE edge.tenant_id = engram.current_tenant_id()
           AND edge.site_id = engram.current_site_id()
           AND (edge.from_claim_id = ANY($1) OR edge.to_claim_id = ANY($1))
           AND ($2::bigint IS NULL OR
                (edge.recorded_at_seconds, edge.recorded_at_nanos) <= ($2, $3))
         ORDER BY edge.edge_id
         LIMIT $4"
    );
    let rows = transaction
        .query(
            &sql,
            &[
                &claim_ids,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_LINEAGE_EDGES + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("parents_visible") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            canonical_v1_lineage_from_row(row).map_err(|_| InspectorReadError::InvalidStoredState)
        })
        .collect()
}

fn query_parts(
    value: Option<&ExactTime>,
) -> Result<(Option<i64>, Option<i32>), InspectorReadError> {
    match value {
        Some(value) => {
            let (seconds, nanos) = value.parts()?;
            Ok((Some(seconds), Some(nanos)))
        }
        None => Ok((None, None)),
    }
}

type EventReferenceMap = BTreeMap<(Uuid, u32), EvidenceRefDto>;

async fn load_event_references(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    lineage: &[CanonicalV1LineageEntry],
) -> Result<EventReferenceMap, InspectorReadError> {
    let mut event_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.provenance().source_event_id().into_bytes()))
        .collect::<BTreeSet<_>>();
    for entry in lineage {
        if let CanonicalV1LineageEntry::Evidence(edge) = entry {
            event_ids.insert(uuid_from_bytes(
                edge.evidence_reference().event_id().into_bytes(),
            ));
        }
    }
    if event_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let event_ids = event_ids.into_iter().collect::<Vec<_>>();
    let rows = transaction
        .query(
            "SELECT reference.event_id, reference.reference_ordinal,
                    reference.evidence_id, catalog.evidence_kind::text AS label
             FROM engram.event_mcap_evidence_references AS reference
             JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = reference.tenant_id
              AND admission.site_id = reference.site_id
              AND admission.event_id = reference.event_id
             JOIN engram.mcap_catalogs AS catalog
               ON catalog.tenant_id = reference.tenant_id
              AND catalog.site_id = reference.site_id
              AND catalog.evidence_id = reference.evidence_id
             WHERE reference.event_id = ANY($1)
             ORDER BY reference.event_id, reference.reference_ordinal
             LIMIT $2",
            &[&event_ids, &(MAX_LINEAGE_EDGES + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    rows.iter()
        .map(|row| {
            let reference = evidence_ref_from_row(row)?;
            Ok(((reference.event_id, reference.reference_ordinal), reference))
        })
        .collect()
}

fn evidence_ref_from_row(row: &Row) -> Result<EvidenceRefDto, InspectorReadError> {
    let event_id: Uuid = row.get("event_id");
    let evidence_id: Uuid = row.get("evidence_id");
    let ordinal: i32 = row.get("reference_ordinal");
    if event_id.get_version_num() != 7 || evidence_id.get_version_num() != 7 {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(EvidenceRefDto {
        event_id,
        reference_ordinal: u32::try_from(ordinal)
            .map_err(|_| InspectorReadError::InvalidStoredState)?,
        evidence_id,
        label: row.try_get::<_, String>("label").ok(),
    })
}

async fn load_affected_beliefs(
    transaction: &Transaction<'_>,
    claims: &[Claim],
    query: &InspectorQuery,
) -> Result<BTreeMap<Uuid, Vec<Uuid>>, InspectorReadError> {
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    if claim_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let rows = transaction
        .query(
            "SELECT DISTINCT affected.claim_id, affected.belief_id
             FROM (
                SELECT link.claim_id, link.belief_id, link.belief_history_id
                FROM engram.belief_history_claims AS link
                WHERE link.claim_id = ANY($1) AND link.belief_contract_version = 1
                UNION
                SELECT link.claim_id, link.belief_id, link.belief_history_id
                FROM engram.belief_history_unresolved_claims AS link
                WHERE link.claim_id = ANY($1) AND link.belief_contract_version = 1
             ) AS affected
             JOIN engram.belief_history AS history
               ON history.belief_history_id = affected.belief_history_id
              AND history.belief_id = affected.belief_id
              AND history.belief_contract_version = 1
             WHERE ($2::bigint IS NULL OR
                    (history.recorded_at_seconds, history.recorded_at_nanos) <= ($2, $3))
             ORDER BY affected.claim_id, affected.belief_id
             LIMIT $4",
            &[
                &claim_ids,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_LINEAGE_EDGES + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_LINEAGE_EDGES)?;
    let mut beliefs = BTreeMap::<Uuid, Vec<Uuid>>::new();
    for row in rows {
        let claim_id: Uuid = row.get("claim_id");
        let belief_id: Uuid = row.get("belief_id");
        if claim_id.get_version_num() != 7 || belief_id.get_version_num() != 7 {
            return Err(InspectorReadError::InvalidStoredState);
        }
        beliefs.entry(claim_id).or_default().push(belief_id);
    }
    Ok(beliefs)
}

async fn load_claim_validator_runs(
    transaction: &Transaction<'_>,
    belief: &BeliefRow,
    claims: &[Claim],
) -> Result<BTreeMap<Uuid, Vec<ClaimValidatorRunDto>>, InspectorReadError> {
    let claim_ids = claims
        .iter()
        .map(|claim| uuid_from_bytes(claim.claim_id().into_bytes()))
        .collect::<Vec<_>>();
    if claim_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let rows = transaction
        .query(
            "SELECT target_claim_id, second_target_claim_id, relation_edge_id,
                    validator_kind, validation_target_kind,
                    validator_contract_version, validator_version, verdict,
                    reason_codes, evaluated_at_seconds, evaluated_at_nanos
             FROM engram.belief_history_replay_validators
             WHERE belief_history_id = $1
               AND belief_id = $2
               AND belief_contract_version = 1
               AND (target_claim_id = ANY($3) OR second_target_claim_id = ANY($3))
             ORDER BY target_claim_id, second_target_claim_id NULLS FIRST,
                      validator_kind, validation_target_sha256,
                      evaluated_at_seconds, evaluated_at_nanos
             LIMIT $4",
            &[
                &belief.belief_history_id,
                &belief.belief_id,
                &claim_ids,
                &(MAX_VALIDATOR_RUNS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_VALIDATOR_RUNS)?;
    let mut output = BTreeMap::<Uuid, Vec<ClaimValidatorRunDto>>::new();
    for row in rows {
        let target_claim_id = checked_uuid(row.get("target_claim_id"))?;
        let second_target_claim_id = row
            .get::<_, Option<Uuid>>("second_target_claim_id")
            .map(checked_uuid)
            .transpose()?;
        let relation_edge_id = row
            .get::<_, Option<Uuid>>("relation_edge_id")
            .map(checked_uuid)
            .transpose()?;
        let contract_version: i16 = row.get("validator_contract_version");
        let run = ClaimValidatorRunDto {
            validator_kind: nonempty(row.get("validator_kind"))?,
            validation_target_kind: nonempty(row.get("validation_target_kind"))?,
            contract_version: u16::try_from(contract_version)
                .map_err(|_| InspectorReadError::InvalidStoredState)?,
            validator_version: nonempty(row.get("validator_version"))?,
            verdict: nonempty(row.get("verdict"))?,
            reason_codes: row.get("reason_codes"),
            evaluated_at: exact_from_columns(&row, "evaluated_at_seconds", "evaluated_at_nanos")?,
            other_target_claim_id: None,
            relation_edge_id,
        };
        output
            .entry(target_claim_id)
            .or_default()
            .push(validator_run_for_focal_claim(
                &run,
                target_claim_id,
                second_target_claim_id,
                target_claim_id,
            )?);
        if let Some(second) = second_target_claim_id {
            output
                .entry(second)
                .or_default()
                .push(validator_run_for_focal_claim(
                    &run,
                    target_claim_id,
                    second_target_claim_id,
                    second,
                )?);
        }
    }
    Ok(output)
}

fn validator_run_for_focal_claim(
    run: &ClaimValidatorRunDto,
    target_claim_id: Uuid,
    second_target_claim_id: Option<Uuid>,
    focal_claim_id: Uuid,
) -> Result<ClaimValidatorRunDto, InspectorReadError> {
    let other_target_claim_id = match second_target_claim_id {
        None if focal_claim_id == target_claim_id => None,
        Some(second) if second != target_claim_id && focal_claim_id == target_claim_id => {
            Some(second)
        }
        Some(second) if second != target_claim_id && focal_claim_id == second => {
            Some(target_claim_id)
        }
        _ => return Err(InspectorReadError::InvalidStoredState),
    };
    let mut focal = run.clone();
    focal.other_target_claim_id = other_target_claim_id;
    Ok(focal)
}

#[allow(
    clippy::too_many_lines,
    reason = "the typed Claim DTO retains all canonical lineage fields"
)]
fn claim_dto(
    claim: &Claim,
    lineage: &[CanonicalV1LineageEntry],
    event_refs: &EventReferenceMap,
    selected_belief_id: Option<Uuid>,
    belief_links: &BeliefLinks,
    validator_runs: &BTreeMap<Uuid, Vec<ClaimValidatorRunDto>>,
    belief_ids_by_claim: &BTreeMap<Uuid, Vec<Uuid>>,
) -> Result<ClaimDto, InspectorReadError> {
    let claim_id = uuid_from_bytes(claim.claim_id().into_bytes());
    let proposition = claim.proposition();
    let provenance = claim.provenance();
    let scope = claim.scope();
    let source_event_id = uuid_from_bytes(provenance.source_event_id().into_bytes());
    let mut edges = Vec::new();
    let mut evidence_refs = Vec::<EvidenceRefDto>::new();
    for entry in lineage {
        match entry {
            CanonicalV1LineageEntry::Claim(edge)
                if edge.source_claim_id().as_bytes() == claim.claim_id().as_bytes()
                    || edge.target_claim_id().as_bytes() == claim.claim_id().as_bytes() =>
            {
                let outgoing = edge.source_claim_id().as_bytes() == claim.claim_id().as_bytes();
                let related = if outgoing {
                    edge.target_claim_id()
                } else {
                    edge.source_claim_id()
                };
                edges.push(ClaimEdgeDto {
                    edge_id: uuid_from_bytes(edge.edge_id().into_bytes()),
                    edge_type: edge.kind().as_str().to_owned(),
                    direction: if outgoing { "OUTGOING" } else { "INCOMING" }.to_owned(),
                    related_claim_id: Some(uuid_from_bytes(related.into_bytes())),
                });
            }
            CanonicalV1LineageEntry::Evidence(edge)
                if edge.claim_id().as_bytes() == claim.claim_id().as_bytes() =>
            {
                let reference = edge.evidence_reference();
                let key = (
                    uuid_from_bytes(reference.event_id().into_bytes()),
                    reference.reference_ordinal(),
                );
                let exact = event_refs
                    .get(&key)
                    .ok_or(InspectorReadError::InvalidStoredState)?;
                if !evidence_refs.iter().any(|value| {
                    value.event_id == exact.event_id
                        && value.reference_ordinal == exact.reference_ordinal
                }) {
                    evidence_refs.push(exact.clone());
                }
            }
            _ => {}
        }
    }
    let relationship_to_belief = if belief_links.supporting_claim_ids.contains(&claim_id) {
        "SUPPORTS"
    } else if belief_links.contradicting_claim_ids.contains(&claim_id) {
        "CONTRADICTS"
    } else if belief_links.unresolved_claim_ids.contains(&claim_id) {
        "UNRESOLVED"
    } else {
        "NOT_IN_SELECTED_BELIEF"
    };
    let dimensions = scope.dimensions();
    Ok(ClaimDto {
        claim_id,
        subject_entity_id: uuid_from_bytes(proposition.subject().into_bytes()),
        predicate: proposition.predicate().as_str().to_owned(),
        object: display_value(proposition.value(), None)?,
        valid_time: interval_dto(claim.valid_time())?,
        recorded_at: exact_timestamp_dto(claim.recorded_at().timestamp())?,
        source_event_id,
        proposed_by_actor_id: uuid_from_bytes(provenance.proposed_by_actor_id().into_bytes()),
        initial_confidence: claim.initial_confidence().get(),
        status: claim.status().as_str().to_owned(),
        relationship_to_belief: relationship_to_belief.to_owned(),
        scope: ScopeDto {
            tenant_id: uuid_from_bytes(scope.tenant_id().into_bytes()),
            site_id: uuid_from_bytes(scope.site_id().into_bytes()),
            organization_scope_id: dimensions
                .organization_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            household_scope_id: dimensions
                .household_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            user_scope_id: dimensions
                .user_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            robot_scope_id: dimensions
                .robot_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            task_scope_id: dimensions
                .task_id()
                .map(|id| uuid_from_bytes(id.into_bytes())),
            purpose: scope.purpose().as_str().to_owned(),
            visibility_groups: scope
                .visibility_groups()
                .map(|value| value.as_str().to_owned())
                .collect(),
        },
        privacy_class: scope.privacy().as_str().to_owned(),
        versions: VersionsDto {
            contract: "1".to_owned(),
            proposer: format!(
                "{}/{}",
                provenance
                    .proposer()
                    .proposer_type()
                    .as_str()
                    .to_ascii_lowercase(),
                provenance.proposer().version().as_str()
            ),
        },
        edges,
        evidence_refs,
        validator_runs: validator_runs.get(&claim_id).cloned().unwrap_or_default(),
        affected_belief_ids: belief_ids_by_claim
            .get(&claim_id)
            .cloned()
            .or_else(|| selected_belief_id.map(|id| vec![id]))
            .unwrap_or_default(),
    })
}

fn interval_dto(
    value: engram_core::claim::WorldValidInterval,
) -> Result<TimeIntervalDto, InspectorReadError> {
    Ok(TimeIntervalDto {
        start: exact_timestamp_dto(value.start())?,
        end: value.end().map(exact_timestamp_dto).transpose()?,
    })
}

fn exact_timestamp_dto(value: ExactTimestamp) -> Result<ExactTime, InspectorReadError> {
    ExactTime::from_parts(
        value.seconds(),
        i32::try_from(value.nanos()).map_err(|_| InspectorReadError::InvalidStoredState)?,
    )
}

fn display_value(
    value: &ScalarValue,
    probability: Option<f64>,
) -> Result<DisplayValueDto, InspectorReadError> {
    let (kind, entity_id, display_value) = match value {
        ScalarValue::Entity(id) => ("ENTITY", Some(uuid_from_bytes(id.into_bytes())), None),
        ScalarValue::String(value) => ("STRING", None, Some(json!(value.as_str()))),
        ScalarValue::Integer(value) => ("INTEGER", None, Some(json!(value.to_string()))),
        ScalarValue::Float(value) => ("FLOAT", None, Some(json!(value.get()))),
        ScalarValue::Boolean(value) => ("BOOLEAN", None, Some(json!(value))),
        ScalarValue::Timestamp(value) => (
            "TIMESTAMP",
            None,
            Some(
                serde_json::to_value(exact_timestamp_dto(*value)?)
                    .map_err(|_| InspectorReadError::InvalidStoredState)?,
            ),
        ),
        ScalarValue::Duration(value) => (
            "DURATION",
            None,
            Some(json!({"seconds": value.seconds().to_string(), "nanos": value.nanos()})),
        ),
        ScalarValue::Json(value) => ("JSON", None, Some(protobuf_struct_json(value.as_struct())?)),
        ScalarValue::Bytes(value) => (
            "BYTES",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.as_slice())
            )),
        ),
        ScalarValue::SpatialPose(_) => (
            "SPATIAL_POSE",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.draft_protobuf_bytes())
            )),
        ),
        ScalarValue::Geometry(_) => (
            "GEOMETRY",
            None,
            Some(json!(
                base64::engine::general_purpose::STANDARD.encode(value.draft_protobuf_bytes())
            )),
        ),
    };
    Ok(DisplayValueDto {
        kind: kind.to_owned(),
        entity_id,
        display: None,
        value: display_value,
        probability,
    })
}

fn protobuf_struct_json(value: &prost_types::Struct) -> Result<Value, InspectorReadError> {
    let fields = value
        .fields
        .iter()
        .map(|(key, value)| Ok((key.clone(), protobuf_value_json(value)?)))
        .collect::<Result<serde_json::Map<_, _>, InspectorReadError>>()?;
    Ok(Value::Object(fields))
}

fn protobuf_value_json(value: &prost_types::Value) -> Result<Value, InspectorReadError> {
    use prost_types::value::Kind;
    match value.kind.as_ref() {
        Some(Kind::NullValue(0)) => Ok(Value::Null),
        Some(Kind::NumberValue(value)) if value.is_finite() => Ok(json!(value)),
        Some(Kind::StringValue(value)) => Ok(json!(value)),
        Some(Kind::BoolValue(value)) => Ok(json!(value)),
        Some(Kind::StructValue(value)) => protobuf_struct_json(value),
        Some(Kind::ListValue(value)) => value
            .values
            .iter()
            .map(protobuf_value_json)
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        _ => Err(InspectorReadError::InvalidStoredState),
    }
}

enum BeliefLookup {
    Entity(Uuid),
    Claim(Uuid),
    Belief(Uuid),
}

struct BeliefRow {
    belief_history_id: Uuid,
    belief_id: Uuid,
    subject_entity_id: Uuid,
    predicate: String,
    selected_value: Option<Value>,
    alternative_values: Vec<Value>,
    probability: f64,
    status: String,
    projection_version: String,
    adjudicator_version: String,
    projection_revision: i64,
    valid_time: TimeIntervalDto,
    evaluated_at: ExactTime,
    computed_at: ExactTime,
    recorded_at: ExactTime,
    scope: ScopeDto,
    privacy_class: String,
    independent_evidence_count: u32,
    validator_reason_codes: Vec<String>,
    validator_runs: Vec<ValidatorRunDto>,
    snapshot: Value,
}

fn require_unambiguous_belief(rows: &[BeliefRow]) -> Result<(), InspectorReadError> {
    require_unambiguous_ids(rows.iter().map(|row| row.belief_id))
}

fn require_unambiguous_ids(ids: impl IntoIterator<Item = Uuid>) -> Result<(), InspectorReadError> {
    let belief_ids = ids.into_iter().collect::<BTreeSet<_>>();
    if belief_ids.len() <= 1 {
        Ok(())
    } else {
        Err(InspectorReadError::Ambiguous)
    }
}

const fn focus_has_resource(kind: FocusKind, belief_present: bool) -> bool {
    !matches!(kind, FocusKind::Belief) || belief_present
}

#[allow(
    clippy::too_many_lines,
    reason = "one exact v1 projection supports three bounded focus keys"
)]
async fn load_belief_rows(
    transaction: &Transaction<'_>,
    lookup: BeliefLookup,
    query: &InspectorQuery,
) -> Result<Vec<BeliefRow>, InspectorReadError> {
    let (recorded_seconds, recorded_nanos) = query_parts(query.recorded_as_of.as_ref())?;
    let columns = "history.belief_history_id, history.belief_id,
            history.tenant_id, history.site_id,
            history.belief_contract_version, history.subject_entity_id,
            history.predicate, history.selected_value, history.alternative_values,
            history.probability, history.status::text AS status,
            history.projection_version, history.adjudicator_version,
            history.projection_revision, history.valid_from_seconds,
            history.valid_from_nanos, history.valid_until_seconds,
            history.valid_until_nanos, history.evaluated_at_seconds,
            history.evaluated_at_nanos, history.computed_at_seconds,
            history.computed_at_nanos, history.recorded_at_seconds,
            history.recorded_at_nanos, history.organization_scope_id,
            history.household_scope_id, history.user_scope_id,
            history.robot_scope_id, history.task_scope_id,
            history.purpose_scope, history.visibility_groups,
            history.privacy_class::text AS privacy_class,
            history.projection_profile, history.independent_evidence_count,
            ARRAY(
                SELECT DISTINCT reason
                FROM engram.belief_history_validator_snapshots AS validator,
                     unnest(validator.reason_codes) AS reason
                WHERE validator.belief_history_id = history.belief_history_id
                  AND validator.belief_contract_version = 1
                ORDER BY reason
            ) AS validator_reason_codes,
            COALESCE((
                SELECT jsonb_agg(jsonb_build_object(
                    'validator_kind', validator.validator_kind,
                    'contract_version', validator.validator_contract_version,
                    'validator_version', validator.validator_version,
                    'verdict', validator.verdict,
                    'reason_codes', validator.reason_codes,
                    'validation_target_sha256', encode(validator.validation_target_sha256, 'hex'),
                    'canonical_result_sha256', encode(validator.canonical_result_sha256, 'hex'),
                    'validator_input_sha256', encode(validator.validator_input_sha256, 'hex')
                ) ORDER BY validator.validator_kind, validator.validation_target_sha256)
                FROM engram.belief_history_validator_snapshots AS validator
                WHERE validator.belief_history_id = history.belief_history_id
                  AND validator.belief_contract_version = 1
            ), '[]'::jsonb) AS validator_runs,
            history.expected_validator_snapshot_count,
            history.snapshot,
            history.canonical_v1_sha256 = public.digest(history.canonical_v1_bytes, 'sha256')
                AS canonical_valid,
            history.projection_output_sha256 = history.canonical_v1_sha256
                AS projection_output_valid,
            history.stable_belief_key_sha256 = public.digest(
                history.stable_belief_key_bytes, 'sha256'
            ) AS stable_key_valid";
    let temporal = "AND ($2::bigint IS NULL OR
            (history.recorded_at_seconds, history.recorded_at_nanos) <= ($2, $3))";
    let (sql, parameter) = match lookup {
        BeliefLookup::Entity(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND history.subject_entity_id = $1
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.belief_id, history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
        BeliefLookup::Belief(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND history.belief_id = $1
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
        BeliefLookup::Claim(id) => (
            format!(
                "SELECT {columns}
                 FROM engram.belief_history AS history
                 WHERE history.tenant_id = engram.current_tenant_id()
                   AND history.site_id = engram.current_site_id()
                   AND EXISTS (
                        SELECT 1
                        FROM engram.belief_history_replay_claims AS replay
                        WHERE replay.tenant_id = history.tenant_id
                          AND replay.site_id = history.site_id
                          AND replay.belief_history_id = history.belief_history_id
                          AND replay.claim_id = $1
                          AND replay.belief_contract_version = 1
                          AND replay.claim_contract_version = 1
                   )
                   AND history.predicate = 'owned_by'
                   AND history.projection_profile = 'OWNED_BY_V1'
                   {temporal}
                 ORDER BY history.recorded_at_seconds, history.recorded_at_nanos,
                          history.belief_id, history.projection_revision
                 LIMIT $4"
            ),
            id,
        ),
    };
    let rows = transaction
        .query(
            &sql,
            &[
                &parameter,
                &recorded_seconds,
                &recorded_nanos,
                &(MAX_BELIEF_REVISIONS + 1),
            ],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_BELIEF_REVISIONS)?;
    rows.iter().map(belief_row).collect()
}

fn belief_row(row: &Row) -> Result<BeliefRow, InspectorReadError> {
    let belief_history_id: Uuid = row.get("belief_history_id");
    let belief_id: Uuid = row.get("belief_id");
    let contract: i16 = row.get("belief_contract_version");
    if contract != 1 || belief_history_id.get_version_num() != 7 || belief_id.get_version_num() != 7
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let subject_entity_id: Uuid = row
        .try_get::<_, Option<Uuid>>("subject_entity_id")
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let projection_revision: i64 = row.get("projection_revision");
    let probability: f64 = row.get("probability");
    let purpose_scope: Vec<String> = row.get("purpose_scope");
    let alternative_values = row
        .get::<_, Value>("alternative_values")
        .as_array()
        .cloned()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let independent_evidence_count: i64 = row.get("independent_evidence_count");
    let validator_runs: Vec<ValidatorRunDto> = serde_json::from_value(row.get("validator_runs"))
        .map_err(|_| InspectorReadError::InvalidStoredState)?;
    let expected_validator_snapshot_count: i32 = row.get("expected_validator_snapshot_count");
    if [belief_history_id, belief_id, subject_entity_id]
        .iter()
        .any(|id| id.get_version_num() != 7)
        || projection_revision <= 0
        || !probability.is_finite()
        || !(0.0..=1.0).contains(&probability)
        || purpose_scope.len() != 1
        || row.get::<_, String>("projection_profile") != "OWNED_BY_V1"
        || !row.get::<_, bool>("canonical_valid")
        || !row.get::<_, bool>("projection_output_valid")
        || !row.get::<_, bool>("stable_key_valid")
        || usize::try_from(expected_validator_snapshot_count).ok() != Some(validator_runs.len())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let status = nonempty(row.get("status"))?;
    let selected_value: Option<Value> = row.get("selected_value");
    if (status == "UNKNOWN" && (selected_value.is_some() || !alternative_values.is_empty()))
        || (status == "DISPUTED" && (selected_value.is_some() || alternative_values.len() < 2))
        || (!matches!(status.as_str(), "UNKNOWN" | "DISPUTED") && selected_value.is_none())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let valid_time = exact_interval_from_columns(
        row,
        "valid_from_seconds",
        "valid_from_nanos",
        "valid_until_seconds",
        "valid_until_nanos",
    )?;
    let scope = ScopeDto {
        tenant_id: row.get("tenant_id"),
        site_id: row.get("site_id"),
        organization_scope_id: row.get("organization_scope_id"),
        household_scope_id: row.get("household_scope_id"),
        user_scope_id: row.get("user_scope_id"),
        robot_scope_id: row.get("robot_scope_id"),
        task_scope_id: row.get("task_scope_id"),
        purpose: purpose_scope[0].clone(),
        visibility_groups: row.get("visibility_groups"),
    };
    Ok(BeliefRow {
        belief_history_id,
        belief_id,
        subject_entity_id,
        predicate: nonempty(row.get("predicate"))?,
        selected_value,
        alternative_values,
        probability,
        status,
        projection_version: nonempty(row.get("projection_version"))?,
        adjudicator_version: nonempty(row.get("adjudicator_version"))?,
        projection_revision,
        valid_time,
        evaluated_at: exact_from_columns(row, "evaluated_at_seconds", "evaluated_at_nanos")?,
        computed_at: exact_from_columns(row, "computed_at_seconds", "computed_at_nanos")?,
        recorded_at: exact_from_columns(row, "recorded_at_seconds", "recorded_at_nanos")?,
        scope,
        privacy_class: nonempty(row.get("privacy_class"))?,
        independent_evidence_count: u32::try_from(independent_evidence_count)
            .map_err(|_| InspectorReadError::InvalidStoredState)?,
        validator_reason_codes: row.get("validator_reason_codes"),
        validator_runs,
        snapshot: row.get("snapshot"),
    })
}

fn exact_from_columns(
    row: &Row,
    seconds: &str,
    nanos: &str,
) -> Result<ExactTime, InspectorReadError> {
    ExactTime::from_parts(row.get(seconds), row.get(nanos))
}

fn exact_interval_from_columns(
    row: &Row,
    from_seconds: &str,
    from_nanos: &str,
    until_seconds: &str,
    until_nanos: &str,
) -> Result<TimeIntervalDto, InspectorReadError> {
    let start = ExactTime::from_parts(row.get(from_seconds), row.get(from_nanos))?;
    let end_seconds: Option<i64> = row.get(until_seconds);
    let end_nanos: Option<i32> = row.get(until_nanos);
    let end = match (end_seconds, end_nanos) {
        (None, None) => None,
        (Some(seconds), Some(nanos)) => Some(ExactTime::from_parts(seconds, nanos)?),
        _ => return Err(InspectorReadError::InvalidStoredState),
    };
    if end.as_ref().is_some_and(|value| {
        value
            .parts()
            .ok()
            .zip(start.parts().ok())
            .is_none_or(|(end, start)| end <= start)
    }) {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(TimeIntervalDto { start, end })
}

#[allow(
    clippy::struct_field_names,
    reason = "claim and edge ID sets are intentionally explicit"
)]
#[derive(Clone, Default)]
struct BeliefLinks {
    supporting_claim_ids: BTreeSet<Uuid>,
    contradicting_claim_ids: BTreeSet<Uuid>,
    unresolved_claim_ids: BTreeSet<Uuid>,
    claim_edge_ids: BTreeSet<Uuid>,
    replay_claim_ids: BTreeSet<Uuid>,
    replay_edge_ids: BTreeSet<Uuid>,
}

#[allow(
    clippy::too_many_lines,
    reason = "all normalized and replay lineage tables are bounded and cross-checked per revision"
)]
async fn load_belief_links_for_rows(
    transaction: &Transaction<'_>,
    beliefs: &[BeliefRow],
) -> Result<BTreeMap<Uuid, BeliefLinks>, InspectorReadError> {
    if beliefs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let history_ids = beliefs
        .iter()
        .map(|belief| belief.belief_history_id)
        .collect::<Vec<_>>();
    let mut output = BTreeMap::new();
    for history_id in &history_ids {
        if output.insert(*history_id, BeliefLinks::default()).is_some() {
            return Err(InspectorReadError::InvalidStoredState);
        }
    }
    let claim_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id, relationship::text AS relationship
             FROM engram.belief_history_claims
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, claim_id, relationship
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&claim_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let unresolved_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id
             FROM engram.belief_history_unresolved_claims
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, claim_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&unresolved_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let edge_rows = transaction
        .query(
            "SELECT belief_history_id, edge_id
             FROM engram.belief_history_claim_edges
             WHERE belief_history_id = ANY($1) AND belief_contract_version = 1
             ORDER BY belief_history_id, edge_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_EDGE_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&edge_rows, MAX_HISTORY_EDGE_LINKS)?;
    let replay_claim_rows = transaction
        .query(
            "SELECT belief_history_id, claim_id
             FROM engram.belief_history_replay_claims
             WHERE belief_history_id = ANY($1)
               AND belief_contract_version = 1 AND claim_contract_version = 1
             ORDER BY belief_history_id, claim_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_CLAIM_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&replay_claim_rows, MAX_HISTORY_CLAIM_LINKS)?;
    let replay_edge_rows = transaction
        .query(
            "SELECT belief_history_id, edge_id
             FROM engram.belief_history_replay_claim_edges
             WHERE belief_history_id = ANY($1)
               AND belief_contract_version = 1
               AND claim_edge_contract_version = 1
             ORDER BY belief_history_id, edge_id
             LIMIT $2",
            &[&history_ids, &(MAX_HISTORY_EDGE_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&replay_edge_rows, MAX_HISTORY_EDGE_LINKS)?;

    for row in claim_rows {
        let links = links_for_row(&mut output, &row)?;
        let claim_id = checked_uuid(row.get("claim_id"))?;
        match row.get::<_, String>("relationship").as_str() {
            "SUPPORTS" => links.supporting_claim_ids.insert(claim_id),
            "CONTRADICTS" => links.contradicting_claim_ids.insert(claim_id),
            _ => return Err(InspectorReadError::InvalidStoredState),
        };
    }
    for row in unresolved_rows {
        links_for_row(&mut output, &row)?
            .unresolved_claim_ids
            .insert(checked_uuid(row.get("claim_id"))?);
    }
    for row in edge_rows {
        links_for_row(&mut output, &row)?
            .claim_edge_ids
            .insert(checked_uuid(row.get("edge_id"))?);
    }
    for row in replay_claim_rows {
        links_for_row(&mut output, &row)?
            .replay_claim_ids
            .insert(checked_uuid(row.get("claim_id"))?);
    }
    for row in replay_edge_rows {
        links_for_row(&mut output, &row)?
            .replay_edge_ids
            .insert(checked_uuid(row.get("edge_id"))?);
    }
    for links in output.values() {
        validate_belief_links(links)?;
    }
    Ok(output)
}

fn links_for_row<'a>(
    links: &'a mut BTreeMap<Uuid, BeliefLinks>,
    row: &Row,
) -> Result<&'a mut BeliefLinks, InspectorReadError> {
    let history_id = checked_uuid(row.get("belief_history_id"))?;
    links
        .get_mut(&history_id)
        .ok_or(InspectorReadError::InvalidStoredState)
}

fn validate_belief_links(links: &BeliefLinks) -> Result<(), InspectorReadError> {
    if !links
        .supporting_claim_ids
        .is_subset(&links.replay_claim_ids)
        || !links
            .contradicting_claim_ids
            .is_subset(&links.replay_claim_ids)
        || !links
            .unresolved_claim_ids
            .is_subset(&links.replay_claim_ids)
        || !links.claim_edge_ids.is_subset(&links.replay_edge_ids)
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn checked_uuid(value: Uuid) -> Result<Uuid, InspectorReadError> {
    if value.get_version_num() == 7 {
        Ok(value)
    } else {
        Err(InspectorReadError::InvalidStoredState)
    }
}

#[derive(Clone, Debug)]
struct BeliefSegment {
    selected_value: Option<DisplayValueDto>,
    alternative_values: Vec<DisplayValueDto>,
    probability: f64,
    status: String,
    valid_time: TimeIntervalDto,
    projection_version: String,
    adjudicator_version: String,
    supporting_claim_ids: Vec<Uuid>,
    contradicting_claim_ids: Vec<Uuid>,
    unresolved_claim_ids: Vec<Uuid>,
    claim_edge_ids: Vec<Uuid>,
    evidence_keys: Vec<(Uuid, u32)>,
}

type BeliefDtoBundle = (Option<BeliefDto>, Vec<BeliefHistoryDto>, Vec<ConflictDto>);

#[allow(
    clippy::too_many_lines,
    reason = "current, history, and conflicts share one validated segment parse"
)]
fn belief_dtos(
    selected_row: &BeliefRow,
    rows: &[BeliefRow],
    links_by_history: &BTreeMap<Uuid, BeliefLinks>,
    event_refs: &EventReferenceMap,
    query: &InspectorQuery,
) -> Result<BeliefDtoBundle, InspectorReadError> {
    let links = links_by_history
        .get(&selected_row.belief_history_id)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_belief_scope(&selected_row.scope)?;
    let current_json = selected_row
        .snapshot
        .get("current")
        .ok_or(InspectorReadError::InvalidStoredState)?;
    validate_snapshot_header(selected_row)?;
    let current = belief_segment(current_json)?;
    validate_current_projection(selected_row, &current, links)?;
    let mut candidates = vec![current_json];
    if let Some(history) = selected_row
        .snapshot
        .get("history")
        .and_then(Value::as_array)
    {
        candidates.extend(history);
    } else {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let active = select_belief_segment(&candidates, query.world_at.as_ref())?;

    let mut previous = None;
    let mut history = Vec::new();
    for row in rows
        .iter()
        .filter(|row| row.belief_id == selected_row.belief_id)
    {
        validate_snapshot_header(row)?;
        let segment = belief_segment(
            row.snapshot
                .get("current")
                .ok_or(InspectorReadError::InvalidStoredState)?,
        )?;
        let row_links = links_by_history
            .get(&row.belief_history_id)
            .ok_or(InspectorReadError::InvalidStoredState)?;
        validate_current_projection(row, &segment, row_links)?;
        let mut change_reason_codes = row.validator_reason_codes.clone();
        for reason in structural_change_reasons(previous.as_ref(), &segment)? {
            if !change_reason_codes.contains(&reason) {
                change_reason_codes.push(reason);
            }
        }
        history.push(BeliefHistoryDto {
            belief_history_id: row.belief_history_id,
            projection_revision: row.projection_revision.to_string(),
            selected_value: segment.selected_value.clone(),
            alternative_values: segment.alternative_values.clone(),
            probability: segment.probability,
            status: segment.status.clone(),
            valid_time: segment.valid_time.clone(),
            evaluated_at: row.evaluated_at.clone(),
            computed_at: row.computed_at.clone(),
            recorded_at: row.recorded_at.clone(),
            versions: BeliefVersionsDto {
                projection: segment.projection_version.clone(),
                adjudicator: segment.adjudicator_version.clone(),
            },
            supporting_claim_ids: segment.supporting_claim_ids.clone(),
            contradicting_claim_ids: segment.contradicting_claim_ids.clone(),
            unresolved_claim_ids: segment.unresolved_claim_ids.clone(),
            validator_runs: row.validator_runs.clone(),
            change_reason_codes,
        });
        previous = Some(segment);
    }

    let Some(active) = active else {
        return Ok((None, history, Vec::new()));
    };
    ensure_segment_in_replay(&active, links)?;
    let evidence_refs = active
        .evidence_keys
        .iter()
        .map(|key| {
            event_refs
                .get(key)
                .cloned()
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let dominant_evidence_roots = evidence_refs
        .iter()
        .map(|reference| reference.event_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let conflicts = if active.status == "DISPUTED" {
        vec![ConflictDto {
            belief_id: selected_row.belief_id,
            status: "UNRESOLVED".to_owned(),
            summary: "Canonical DISPUTED alternatives remain unresolved.".to_owned(),
            alternative_values: active.alternative_values.clone(),
            contradicting_claim_ids: active.contradicting_claim_ids.clone(),
            unresolved_claim_ids: active.unresolved_claim_ids.clone(),
        }]
    } else {
        Vec::new()
    };
    let belief = BeliefDto {
        belief_id: selected_row.belief_id,
        projection_revision: selected_row.projection_revision.to_string(),
        subject_entity_id: selected_row.subject_entity_id,
        predicate: selected_row.predicate.clone(),
        selected_value: active.selected_value,
        alternative_values: active.alternative_values,
        probability: active.probability,
        status: active.status,
        valid_time: active.valid_time,
        evaluated_at: selected_row.evaluated_at.clone(),
        computed_at: selected_row.computed_at.clone(),
        versions: BeliefVersionsDto {
            projection: active.projection_version,
            adjudicator: active.adjudicator_version,
        },
        scope: selected_row.scope.clone(),
        privacy_class: selected_row.privacy_class.clone(),
        supporting_claim_ids: active.supporting_claim_ids,
        contradicting_claim_ids: active.contradicting_claim_ids,
        unresolved_claim_ids: active.unresolved_claim_ids,
        claim_edge_ids: active.claim_edge_ids,
        independent_evidence_count: selected_row.independent_evidence_count,
        dominant_evidence_roots,
        evidence_refs,
    };
    Ok((Some(belief), history, conflicts))
}

fn select_belief_segment(
    candidates: &[&Value],
    world_at: Option<&ExactTime>,
) -> Result<Option<BeliefSegment>, InspectorReadError> {
    let segments = candidates
        .iter()
        .map(|value| belief_segment(value))
        .collect::<Result<Vec<_>, _>>()?;
    let Some(world_at) = world_at else {
        return Ok(segments.into_iter().next());
    };
    let mut matching = segments
        .into_iter()
        .filter(|segment| interval_contains(&segment.valid_time, world_at))
        .collect::<Vec<_>>();
    if matching.len() > 1 {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(matching.pop())
    }
}

fn structural_change_reasons(
    previous: Option<&BeliefSegment>,
    current: &BeliefSegment,
) -> Result<Vec<String>, InspectorReadError> {
    let Some(previous) = previous else {
        return Ok(vec!["INITIAL_PROJECTION".to_owned()]);
    };
    let mut reasons = Vec::new();
    if previous.status != current.status {
        reasons.push("STATUS_CHANGED".to_owned());
    }
    if previous.probability.to_bits() != current.probability.to_bits() {
        reasons.push("PROBABILITY_CHANGED".to_owned());
    }
    if serde_json::to_value(&previous.selected_value)
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        != serde_json::to_value(&current.selected_value)
            .map_err(|_| InspectorReadError::InvalidStoredState)?
    {
        reasons.push("SELECTED_VALUE_CHANGED".to_owned());
    }
    if serde_json::to_value(&previous.alternative_values)
        .map_err(|_| InspectorReadError::InvalidStoredState)?
        != serde_json::to_value(&current.alternative_values)
            .map_err(|_| InspectorReadError::InvalidStoredState)?
    {
        reasons.push("ALTERNATIVES_CHANGED".to_owned());
    }
    if previous.valid_time.start.parts()? != current.valid_time.start.parts()?
        || previous
            .valid_time
            .end
            .as_ref()
            .map(ExactTime::parts)
            .transpose()?
            != current
                .valid_time
                .end
                .as_ref()
                .map(ExactTime::parts)
                .transpose()?
    {
        reasons.push("VALID_TIME_CHANGED".to_owned());
    }
    if previous.supporting_claim_ids != current.supporting_claim_ids
        || previous.contradicting_claim_ids != current.contradicting_claim_ids
        || previous.unresolved_claim_ids != current.unresolved_claim_ids
        || previous.claim_edge_ids != current.claim_edge_ids
    {
        reasons.push("LINEAGE_CHANGED".to_owned());
    }
    if reasons.is_empty() {
        reasons.push("RECOMPUTED_EQUIVALENT_PROJECTION".to_owned());
    }
    Ok(reasons)
}

fn validate_belief_scope(scope: &ScopeDto) -> Result<(), InspectorReadError> {
    if scope.tenant_id.get_version_num() != 7
        || scope.site_id.get_version_num() != 7
        || scope.purpose.trim().is_empty()
        || [
            scope.organization_scope_id,
            scope.household_scope_id,
            scope.user_scope_id,
            scope.robot_scope_id,
            scope.task_scope_id,
        ]
        .into_iter()
        .flatten()
        .any(|id| id.get_version_num() != 7)
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn validate_snapshot_header(row: &BeliefRow) -> Result<(), InspectorReadError> {
    let snapshot = row
        .snapshot
        .as_object()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let target = snapshot
        .get("target")
        .and_then(Value::as_object)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    if snapshot
        .get("belief_contract_version")
        .and_then(Value::as_i64)
        != Some(1)
        || target.get("subject_entity_id").and_then(Value::as_str)
            != Some(row.subject_entity_id.hyphenated().to_string().as_str())
        || target.get("predicate").and_then(Value::as_str) != Some(row.predicate.as_str())
        || row.predicate != "owned_by"
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn validate_current_projection(
    row: &BeliefRow,
    current: &BeliefSegment,
    links: &BeliefLinks,
) -> Result<(), InspectorReadError> {
    let selected = row
        .selected_value
        .as_ref()
        .map(belief_display_value)
        .transpose()?;
    let alternatives = row
        .alternative_values
        .iter()
        .map(belief_display_value)
        .collect::<Result<Vec<_>, _>>()?;
    if serde_json::to_value(&selected).ok() != serde_json::to_value(&current.selected_value).ok()
        || serde_json::to_value(&alternatives).ok()
            != serde_json::to_value(&current.alternative_values).ok()
        || current.status != row.status
        || current.probability.to_bits() != row.probability.to_bits()
        || current.valid_time.start.parts()? != row.valid_time.start.parts()?
        || current
            .valid_time
            .end
            .as_ref()
            .map(ExactTime::parts)
            .transpose()?
            != row
                .valid_time
                .end
                .as_ref()
                .map(ExactTime::parts)
                .transpose()?
        || current.projection_version != row.projection_version
        || current.adjudicator_version != row.adjudicator_version
        || current
            .supporting_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.supporting_claim_ids
        || current
            .contradicting_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.contradicting_claim_ids
        || current
            .unresolved_claim_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.unresolved_claim_ids
        || current
            .claim_edge_ids
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            != links.claim_edge_ids
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(())
}

fn ensure_segment_in_replay(
    segment: &BeliefSegment,
    links: &BeliefLinks,
) -> Result<(), InspectorReadError> {
    let claims = segment
        .supporting_claim_ids
        .iter()
        .chain(&segment.contradicting_claim_ids)
        .chain(&segment.unresolved_claim_ids);
    if claims
        .clone()
        .any(|id| !links.replay_claim_ids.contains(id))
        || segment
            .claim_edge_ids
            .iter()
            .any(|id| !links.replay_edge_ids.contains(id))
    {
        Err(InspectorReadError::InvalidStoredState)
    } else {
        Ok(())
    }
}

fn belief_segment(value: &Value) -> Result<BeliefSegment, InspectorReadError> {
    let object = value
        .as_object()
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let selected_value = object
        .get("selected_value")
        .filter(|value| !value.is_null())
        .map(belief_display_value)
        .transpose()?;
    let alternative_values = object
        .get("alternative_values")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .map(belief_display_value)
        .collect::<Result<Vec<_>, _>>()?;
    let probability = object
        .get("probability")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && (0.0..=1.0).contains(value))
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let status = object
        .get("status")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    if (status == "UNKNOWN" && (selected_value.is_some() || !alternative_values.is_empty()))
        || (status == "DISPUTED" && (selected_value.is_some() || alternative_values.len() < 2))
        || (!matches!(status.as_str(), "UNKNOWN" | "DISPUTED") && selected_value.is_none())
    {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let valid_time = interval_from_json(
        object
            .get("valid_time")
            .ok_or(InspectorReadError::InvalidStoredState)?,
    )?;
    let lineage = object
        .get("lineage")
        .and_then(Value::as_object)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let claim_edge_ids = lineage
        .get("claim_relations")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .chain(
            lineage
                .get("evidence_relations")
                .and_then(Value::as_array)
                .ok_or(InspectorReadError::InvalidStoredState)?
                .iter(),
        )
        .map(|value| json_uuid(value, "edge_id"))
        .collect::<Result<Vec<_>, _>>()?;
    let evidence_keys = lineage
        .get("evidence_relations")
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?
        .iter()
        .map(|value| {
            let event_id = json_uuid(value, "event_id")?;
            let ordinal = value
                .get("reference_ordinal")
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(InspectorReadError::InvalidStoredState)?;
            Ok((event_id, ordinal))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BeliefSegment {
        selected_value,
        alternative_values,
        probability,
        status,
        valid_time,
        projection_version: object
            .get("projection_version")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(InspectorReadError::InvalidStoredState)?,
        adjudicator_version: object
            .get("adjudicator_version")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(InspectorReadError::InvalidStoredState)?,
        supporting_claim_ids: json_uuid_array(lineage, "supporting_claim_ids")?,
        contradicting_claim_ids: json_uuid_array(lineage, "contradicting_claim_ids")?,
        unresolved_claim_ids: json_uuid_array(lineage, "unresolved_claim_ids")?,
        claim_edge_ids,
        evidence_keys,
    })
}

fn belief_display_value(value: &Value) -> Result<DisplayValueDto, InspectorReadError> {
    let entity_id = json_uuid(value, "entity_id")?;
    Ok(DisplayValueDto {
        kind: "ENTITY".to_owned(),
        entity_id: Some(entity_id),
        display: None,
        value: None,
        probability: None,
    })
}

fn interval_from_json(value: &Value) -> Result<TimeIntervalDto, InspectorReadError> {
    let start = exact_time_from_json(
        value
            .get("start")
            .ok_or(InspectorReadError::InvalidStoredState)?,
    )?;
    let end = value
        .get("end")
        .filter(|value| !value.is_null())
        .map(exact_time_from_json)
        .transpose()?;
    Ok(TimeIntervalDto { start, end })
}

fn exact_time_from_json(value: &Value) -> Result<ExactTime, InspectorReadError> {
    let seconds = value
        .get("seconds")
        .and_then(Value::as_i64)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let nanos = value
        .get("nanos")
        .and_then(Value::as_u64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or(InspectorReadError::InvalidStoredState)?;
    ExactTime::from_parts(seconds, nanos)
}

fn json_uuid(value: &Value, name: &str) -> Result<Uuid, InspectorReadError> {
    value
        .get(name)
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .and_then(|value| (value.get_version_num() == 7).then_some(value))
        .ok_or(InspectorReadError::InvalidStoredState)
}

fn json_uuid_array(
    object: &serde_json::Map<String, Value>,
    name: &str,
) -> Result<Vec<Uuid>, InspectorReadError> {
    let values = object
        .get(name)
        .and_then(Value::as_array)
        .ok_or(InspectorReadError::InvalidStoredState)?;
    let output = values
        .iter()
        .map(|value| {
            value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .and_then(|value| (value.get_version_num() == 7).then_some(value))
                .ok_or(InspectorReadError::InvalidStoredState)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if output.iter().copied().collect::<BTreeSet<_>>().len() != output.len() {
        return Err(InspectorReadError::InvalidStoredState);
    }
    Ok(output)
}

fn interval_contains(interval: &TimeIntervalDto, value: &ExactTime) -> bool {
    let Ok(value) = value.parts() else {
        return false;
    };
    let Ok(start) = interval.start.parts() else {
        return false;
    };
    time_at_or_before(start, value)
        && interval
            .end
            .as_ref()
            .and_then(|end| end.parts().ok())
            .is_none_or(|end| value < end)
}

const fn time_at_or_before(left: (i64, i32), right: (i64, i32)) -> bool {
    left.0 < right.0 || (left.0 == right.0 && left.1 <= right.1)
}

async fn load_corrections(
    transaction: &Transaction<'_>,
    claim_ids: &[Uuid],
    query: &InspectorQuery,
    belief_links: &BeliefLinks,
) -> Result<Vec<CorrectionDto>, InspectorReadError> {
    if claim_ids.is_empty() {
        return Ok(Vec::new());
    }
    let recorded_as_of = query
        .recorded_as_of
        .as_ref()
        .map(ExactTime::database_projection)
        .transpose()?;
    let rows = transaction
        .query(
            "SELECT audit.correction_event_id, audit.target_claim_id,
                    audit.new_claim_id, audit.corrects_edge_id,
                    audit.evidence_edge_id, audit.actor_id, audit.accepted_at,
                    admission.event_id IS NOT NULL AS admitted
             FROM engram.memory_correction_audit AS audit
             LEFT JOIN engram.event_admission_records AS admission
               ON admission.tenant_id = audit.tenant_id
              AND admission.site_id = audit.site_id
              AND admission.event_id = audit.correction_event_id
             WHERE (audit.target_claim_id = ANY($1) OR audit.new_claim_id = ANY($1))
               AND ($2::timestamptz IS NULL OR audit.accepted_at <= $2)
             ORDER BY audit.accepted_at, audit.correction_event_id
             LIMIT $3",
            &[&claim_ids, &recorded_as_of, &(MAX_ENTITY_LINKS + 1)],
        )
        .await
        .map_err(|_| InspectorReadError::Database)?;
    require_bound(&rows, MAX_ENTITY_LINKS)?;
    rows.iter()
        .map(|row| {
            if !row.get::<_, bool>("admitted") {
                return Err(InspectorReadError::InvalidStoredState);
            }
            let new_claim_id = checked_uuid(row.get("new_claim_id"))?;
            let corrects_edge_id = checked_uuid(row.get("corrects_edge_id"))?;
            Ok(CorrectionDto {
                correction_event_id: checked_uuid(row.get("correction_event_id"))?,
                target_claim_id: checked_uuid(row.get("target_claim_id"))?,
                new_claim_id,
                corrects_edge_id,
                evidence_edge_id: row
                    .get::<_, Option<Uuid>>("evidence_edge_id")
                    .map(checked_uuid)
                    .transpose()?,
                actor_id: checked_uuid(row.get("actor_id"))?,
                accepted_at: ExactTime::from_database(row.get("accepted_at"))?,
                propagation_state: correction_propagation_state(
                    new_claim_id,
                    corrects_edge_id,
                    belief_links,
                )
                .to_owned(),
            })
        })
        .collect()
}

fn correction_propagation_state(
    new_claim_id: Uuid,
    corrects_edge_id: Uuid,
    belief_links: &BeliefLinks,
) -> &'static str {
    if belief_links.replay_claim_ids.contains(&new_claim_id)
        && belief_links.replay_edge_ids.contains(&corrects_edge_id)
    {
        "PROJECTED"
    } else {
        "ACCEPTED_PENDING_PROJECTION"
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InspectorReadError {
    Database,
    InvalidStoredState,
    ResourceLimit,
    Ambiguous,
}

#[cfg(test)]
#[derive(Clone)]
struct FixtureInspectorData {
    envelope: InspectorEnvelope,
}

#[cfg(test)]
impl InspectorData for FixtureInspectorData {
    fn read(&self, request: InspectorRequest) -> ReadFuture<'_> {
        let envelope = self.envelope.clone().for_request(request);
        Box::pin(async move { Ok(Some(envelope)) })
    }
}

struct InspectorHttpError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
    retryable: bool,
    recovery: &'static str,
}

impl InspectorHttpError {
    const fn access_denied() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            code: "ENGRAM_MEMORY_ACCESS_DENIED",
            message: "memory Inspector access was denied",
            retryable: false,
            recovery: "Present the configured local memory capability.",
        }
    }

    const fn invalid() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "ENGRAM_INVALID_ARGUMENT",
            message: "memory Inspector request is invalid",
            retryable: false,
            recovery: "Correct the resource identity or exact temporal cuts and retry.",
        }
    }

    const fn not_configured() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "ENGRAM_NOT_CONFIGURED",
            message: "memory Inspector is not configured",
            retryable: false,
            recovery: "Configure the scoped PostgreSQL memory Inspector and restart.",
        }
    }

    const fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            code: "ENGRAM_NOT_FOUND",
            message: "memory Inspector resource was not found",
            retryable: false,
            recovery: "Check the authorized scoped resource identity.",
        }
    }

    const fn from_read(error: InspectorReadError) -> Self {
        match error {
            InspectorReadError::Database => Self {
                status: StatusCode::SERVICE_UNAVAILABLE,
                code: "ENGRAM_STORAGE_UNAVAILABLE",
                message: "memory Inspector storage is unavailable",
                retryable: true,
                recovery: "Retry after scoped PostgreSQL storage is available.",
            },
            InspectorReadError::InvalidStoredState => Self {
                status: StatusCode::INTERNAL_SERVER_ERROR,
                code: "ENGRAM_INVALID_STORED_STATE",
                message: "memory Inspector encountered invalid durable state",
                retryable: false,
                recovery: "Inspect the canonical memory contracts before retrying.",
            },
            InspectorReadError::ResourceLimit => Self {
                status: StatusCode::PAYLOAD_TOO_LARGE,
                code: "ENGRAM_RESOURCE_LIMIT",
                message: "memory Inspector result exceeds its bounded limit",
                retryable: false,
                recovery: "Narrow the requested resource or temporal cuts.",
            },
            InspectorReadError::Ambiguous => Self {
                status: StatusCode::CONFLICT,
                code: "ENGRAM_AMBIGUOUS_RESULT",
                message: "memory Inspector resource resolves to multiple Beliefs",
                retryable: false,
                recovery: "Open one exact Belief identity instead.",
            },
        }
    }
}

impl IntoResponse for InspectorHttpError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "error": {
                    "code": self.code,
                    "message": self.message,
                    "retryable": self.retryable,
                    "trace_id": null,
                    "related_object_ids": [],
                    "reason_code": null,
                    "suggested_recovery": self.recovery,
                }
            })),
        )
            .into_response()
    }
}

#[cfg(test)]
fn test_router(capability: &str, envelope: InspectorEnvelope) -> Router {
    router(
        InspectorHttpState::enabled(capability, Arc::new(FixtureInspectorData { envelope }))
            .unwrap(),
    )
}

#[cfg(test)]
mod tests {
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use serde_json::{json, Value};
    use tower::ServiceExt as _;

    use super::*;

    const CAPABILITY: &str = "local-memory-inspector-capability-0123456789";
    const ENTITY_ID: &str = "01950000-0000-7000-8000-000000000601";
    const ALICE_ID: &str = "01950000-0000-7000-8000-000000000602";
    const BOB_ID: &str = "01950000-0000-7000-8000-000000000603";

    #[tokio::test]
    async fn capability_precedes_path_and_query_decoding() {
        let app = test_router(CAPABILITY, fixture());
        let unauthorized = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/entities/not-a-uuid?world_at=not-a-time")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauthorized.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            json_body(unauthorized).await["error"]["code"],
            "ENGRAM_MEMORY_ACCESS_DENIED"
        );

        let malformed = app
            .oneshot(
                Request::builder()
                    .uri("/v1/entities/not-a-uuid?world_at=not-a-time")
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn entity_resource_preserves_exact_cuts_and_every_disputed_alternative() {
        let app = test_router(CAPABILITY, fixture());
        let response = app
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/v1/entities/{ENTITY_ID}?world_at=2026-08-05T12%3A34%3A56.123456789Z&recorded_as_of=2026-08-06T01%3A02%3A03.000000004Z"
                    ))
                    .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(
            body["contract_version"],
            "engram.inspector-lineage/draft-v1"
        );
        assert_eq!(
            body["record_time_basis"],
            "DATABASE_PRE_COMMIT_RECORDER_STAMP"
        );
        assert_eq!(body["focus"], json!({"kind": "ENTITY", "id": ENTITY_ID}));
        assert_eq!(
            body["query"]["world_at"],
            json!({
                "seconds": "1785933296",
                "nanos": 123_456_789,
                "rfc3339": "2026-08-05T12:34:56.123456789Z"
            })
        );
        assert_eq!(
            body["query"]["recorded_as_of"],
            json!({
                "seconds": "1785978123",
                "nanos": 4,
                "rfc3339": "2026-08-06T01:02:03.000000004Z"
            })
        );
        assert_eq!(body["entity"]["projection_record_time_evaluated"], false);
        assert_eq!(body["entity"]["entity_type"], Value::Null);
        assert_eq!(body["entity"]["status"], Value::Null);
        assert_eq!(body["entity"]["display_name"], Value::Null);
        assert_eq!(body["entity"]["privacy_scope"], json!([]));
        assert_eq!(body["entity"]["purpose_scope"], json!([]));
        assert_eq!(body["entity"]["aliases"], json!([]));
        assert_eq!(body["belief"]["status"], "DISPUTED");
        assert_eq!(
            body["belief"]["alternative_values"],
            json!([
                {"kind": "ENTITY", "entity_id": ALICE_ID},
                {"kind": "ENTITY", "entity_id": BOB_ID}
            ])
        );
        assert_eq!(
            body["conflicts"][0]["alternative_values"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            body["belief_history"][0]["recorded_at"]["seconds"],
            "1785542402"
        );
        assert_ne!(
            body["belief_history"][0]["recorded_at"],
            body["belief_history"][0]["computed_at"]
        );
    }

    #[tokio::test]
    async fn claim_and_belief_resources_share_the_capability_first_contract() {
        for (resource, id, expected_kind) in [
            ("claims", "01950000-0000-7000-8000-000000000701", "CLAIM"),
            ("beliefs", "01950000-0000-7000-8000-000000000801", "BELIEF"),
        ] {
            let response = test_router(CAPABILITY, fixture())
                .oneshot(
                    Request::builder()
                        .uri(format!("/v1/{resource}/{id}"))
                        .header(MEMORY_CAPABILITY_HEADER, CAPABILITY)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = json_body(response).await;
            assert_eq!(body["focus"], json!({"kind": expected_kind, "id": id}));
            assert_eq!(body["authority_evaluated"], false);
        }
    }

    #[test]
    fn exact_cut_helpers_are_inclusive_for_record_time_and_half_open_for_world_time() {
        assert!(time_at_or_before((10, 5), (10, 5)));
        assert!(!time_at_or_before((10, 6), (10, 5)));
        let interval = TimeIntervalDto {
            start: exact(10, 5),
            end: Some(exact(20, 0)),
        };
        assert!(interval_contains(&interval, &exact(10, 5)));
        assert!(interval_contains(&interval, &exact(19, 999_999_999)));
        assert!(!interval_contains(&interval, &exact(20, 0)));
    }

    #[test]
    fn belief_segment_selection_preserves_disputes_and_reports_no_world_match() {
        let disputed = segment_fixture("DISPUTED", None, 10, Some(20));
        let parsed = belief_segment(&disputed).unwrap();
        assert!(parsed.selected_value.is_none());
        assert_eq!(parsed.alternative_values.len(), 2);
        assert!(select_belief_segment(&[&disputed], Some(&exact(20, 0)))
            .unwrap()
            .is_none());

        let selected = json!({"entity_id": ALICE_ID});
        let malformed = segment_fixture("DISPUTED", Some(&selected), 10, None);
        assert_eq!(
            belief_segment(&malformed).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
        let mut one_alternative = segment_fixture("DISPUTED", None, 10, None);
        one_alternative["alternative_values"] = json!([{"entity_id": ALICE_ID}]);
        assert_eq!(
            belief_segment(&one_alternative).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
    }

    #[test]
    fn ambiguous_belief_resolution_and_empty_belief_focus_fail_closed() {
        let first = Uuid::parse_str("01950000-0000-7000-8000-000000000801").unwrap();
        let second = Uuid::parse_str("01950000-0000-7000-8000-000000000802").unwrap();
        assert_eq!(
            require_unambiguous_ids([first, second]),
            Err(InspectorReadError::Ambiguous)
        );
        assert!(!focus_has_resource(FocusKind::Belief, false));
        assert!(focus_has_resource(FocusKind::Entity, false));
        assert!(focus_has_resource(FocusKind::Claim, false));
        let query = InspectorQuery {
            world_at: Some(exact(20, 0)),
            recorded_as_of: Some(exact(30, 0)),
        };
        let immutable_claim_query = claim_query_for_focus(FocusKind::Claim, &query);
        assert!(immutable_claim_query.world_at.is_none());
        assert_eq!(immutable_claim_query.recorded_as_of, query.recorded_as_of);

        let mut links = BeliefLinks::default();
        assert_eq!(
            correction_propagation_state(first, second, &links),
            "ACCEPTED_PENDING_PROJECTION"
        );
        links.replay_claim_ids.insert(first);
        links.replay_edge_ids.insert(second);
        assert_eq!(
            correction_propagation_state(first, second, &links),
            "PROJECTED"
        );
    }

    #[test]
    fn structural_reasons_distinguish_probability_only_revisions() {
        let previous = belief_segment(&segment_fixture("DISPUTED", None, 10, None)).unwrap();
        let mut changed_json = segment_fixture("DISPUTED", None, 10, None);
        changed_json["probability"] = json!(0.500_000_000_000_000_1);
        let changed = belief_segment(&changed_json).unwrap();
        assert_eq!(
            structural_change_reasons(Some(&previous), &changed).unwrap(),
            vec!["PROBABILITY_CHANGED"]
        );
        assert_eq!(
            structural_change_reasons(Some(&previous), &previous).unwrap(),
            vec!["RECOMPUTED_EQUIVALENT_PROJECTION"]
        );
    }

    #[test]
    fn pair_validator_runs_name_the_counterpart_for_each_claim() {
        let first = Uuid::parse_str("01950000-0000-7000-8000-000000000701").unwrap();
        let second = Uuid::parse_str("01950000-0000-7000-8000-000000000702").unwrap();
        let run = ClaimValidatorRunDto {
            validator_kind: "CLAIM_RELATION".to_owned(),
            validation_target_kind: "CLAIM_PAIR".to_owned(),
            contract_version: 1,
            validator_version: "fixture/v1".to_owned(),
            verdict: "PASS".to_owned(),
            reason_codes: vec![],
            evaluated_at: exact(30, 4),
            other_target_claim_id: None,
            relation_edge_id: None,
        };
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(second), first)
                .unwrap()
                .other_target_claim_id,
            Some(second)
        );
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(second), second)
                .unwrap()
                .other_target_claim_id,
            Some(first)
        );
        assert_eq!(
            validator_run_for_focal_claim(&run, first, Some(first), first).unwrap_err(),
            InspectorReadError::InvalidStoredState
        );
    }

    async fn json_body(response: axum::response::Response) -> Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn fixture() -> InspectorEnvelope {
        serde_json::from_value(json!({
            "contract_version": "engram.inspector-lineage/draft-v1",
            "authority_evaluated": false,
            "access_profile": "engram.local-memory-inspector-capability/v1",
            "record_time_basis": "DATABASE_PRE_COMMIT_RECORDER_STAMP",
            "focus": {"kind": "ENTITY", "id": ENTITY_ID},
            "query": {"world_at": null, "recorded_as_of": null},
            "entity": {
                "entity_id": ENTITY_ID,
                "projection_record_time_evaluated": true,
                "entity_type": "OBJECT_INSTANCE",
                "status": "ACTIVE",
                "canonical_name": null,
                "display_name": "Blue mug",
                "created_at": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"},
                "retired_at": null,
                "privacy_scope": ["HOUSEHOLD"],
                "purpose_scope": ["household"],
                "privacy_class": "PERSONAL",
                "aliases": [],
                "identity_hypotheses": [],
                "merge_split_lineage": []
            },
            "claims": [],
            "belief": {
                "belief_id": "01950000-0000-7000-8000-000000000801",
                "projection_revision": "2",
                "selected_value": null,
                "alternative_values": [
                    {"kind": "ENTITY", "entity_id": ALICE_ID},
                    {"kind": "ENTITY", "entity_id": BOB_ID}
                ],
                "probability": 0.5,
                "status": "DISPUTED",
                "subject_entity_id": ENTITY_ID,
                "predicate": "owned_by",
                "valid_time": {"start": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"}, "end": null},
                "evaluated_at": {"seconds": "1785933296", "nanos": 123_456_789, "rfc3339": "2026-08-05T12:34:56.123456789Z"},
                "computed_at": {"seconds": "1785933296", "nanos": 123_456_789, "rfc3339": "2026-08-05T12:34:56.123456789Z"},
                "versions": {"projection": "fixture/v1", "adjudicator": "fixture/v1"},
                "scope": {
                    "tenant_id": "01950000-0000-7000-8000-000000000501",
                    "site_id": "01950000-0000-7000-8000-000000000502",
                    "organization_scope_id": null,
                    "household_scope_id": null,
                    "user_scope_id": null,
                    "robot_scope_id": null,
                    "task_scope_id": null,
                    "purpose": "household",
                    "visibility_groups": []
                },
                "privacy_class": "PERSONAL",
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "claim_edge_ids": [],
                "independent_evidence_count": 0,
                "dominant_evidence_roots": [],
                "evidence_refs": []
            },
            "belief_history": [{
                "belief_history_id": "01950000-0000-7000-8000-000000000802",
                "projection_revision": "1",
                "selected_value": {"kind": "ENTITY", "entity_id": ALICE_ID},
                "alternative_values": [],
                "probability": 0.9,
                "status": "PROVISIONAL",
                "valid_time": {"start": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"}, "end": null},
                "evaluated_at": {"seconds": "1785542400", "nanos": 0, "rfc3339": "2026-08-01T00:00:00.000000000Z"},
                "computed_at": {"seconds": "1785542401", "nanos": 0, "rfc3339": "2026-08-01T00:00:01.000000000Z"},
                "recorded_at": {"seconds": "1785542402", "nanos": 0, "rfc3339": "2026-08-01T00:00:02.000000000Z"},
                "versions": {"projection": "fixture/v1", "adjudicator": "fixture/v1"},
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "validator_runs": [],
                "change_reason_codes": []
            }],
            "conflicts": [{
                "belief_id": "01950000-0000-7000-8000-000000000801",
                "status": "UNRESOLVED",
                "summary": "Two active ownership claims remain unresolved.",
                "alternative_values": [
                    {"kind": "ENTITY", "entity_id": ALICE_ID},
                    {"kind": "ENTITY", "entity_id": BOB_ID}
                ],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": []
            }],
            "corrections": []
        })).unwrap()
    }

    fn exact(seconds: i64, nanos: i32) -> ExactTime {
        ExactTime::from_parts(seconds, nanos).unwrap()
    }

    fn segment_fixture(
        status: &str,
        selected_value: Option<&Value>,
        start_seconds: i64,
        end_seconds: Option<i64>,
    ) -> Value {
        json!({
            "selected_value": selected_value,
            "alternative_values": [
                {"entity_id": ALICE_ID},
                {"entity_id": BOB_ID}
            ],
            "probability": 0.5,
            "status": status,
            "valid_time": {
                "start": {"seconds": start_seconds, "nanos": 0},
                "end": end_seconds.map(|seconds| json!({"seconds": seconds, "nanos": 0}))
            },
            "projection_version": "fixture/v1",
            "adjudicator_version": "fixture/v1",
            "lineage": {
                "supporting_claim_ids": [],
                "contradicting_claim_ids": [],
                "unresolved_claim_ids": [],
                "claim_relations": [],
                "evidence_relations": []
            }
        })
    }
}
