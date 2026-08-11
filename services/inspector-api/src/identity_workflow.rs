//! Capability-gated Draft HTTP adapter for identity review.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{OriginalUri, Request, State};
use axum::http::header::{CACHE_CONTROL, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::SecondsFormat;
use engram_core::entity::{
    ActorId, ClaimId, EntityId, EventId, EvidenceSegmentId, HumanIdentityOutcome, HypothesisId,
    IdentityCandidate, MergeDecisionBasis, MergeId, ResolutionId, SplitId,
};
use engram_hub::entities::EntityRegistryContext;
use engram_hub::identity::{
    IdentityAppendDisposition, IdentityCase, IdentityMergeAudit, IdentityReceipt,
    IdentityResolutionAudit, IdentityResolutionCommand, IdentityReverseMergeCommand,
    IdentitySplitAudit, IdentityWorkflow, IdentityWorkflowError,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::event_evidence::{constant_time_eq, valid_local_capability};
use crate::ownership::OwnershipStore;

pub(crate) const IDENTITY_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_IDENTITY_CAPABILITY";
pub(crate) const IDENTITY_CAPABILITY_HEADER: &str = "x-engram-identity-capability";
const CONTRACT_VERSION: &str = "engram.identity-review/draft-v1";
const ACCESS_PROFILE: &str = "engram.local-identity-capability/v1";
const CAPABILITY_HASH_CONTEXT: &str = "engram.local-identity-review.capability.v1";
const MAX_BODY_BYTES: usize = 4_096;
const MAX_REASON_BYTES: usize = 256;

type IdentityReadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<IdentitySnapshot>, IdentityDataError>> + Send + 'a>>;
type IdentityWriteFuture<'a> =
    Pin<Box<dyn Future<Output = Result<IdentitySnapshot, IdentityDataError>> + Send + 'a>>;

/// Storage seam isolating HTTP concerns from the accepted Hub workflow.
pub(crate) trait IdentityData: Send + Sync {
    fn read(&self, hypothesis_id: Uuid) -> IdentityReadFuture<'_>;
    fn review(
        &self,
        hypothesis_id: Uuid,
        command: IdentityReviewCommand,
    ) -> IdentityWriteFuture<'_>;
    fn reverse_merge(
        &self,
        merge_id: Uuid,
        command: ReverseMergeCommand,
    ) -> IdentityWriteFuture<'_>;
}

#[derive(Clone)]
pub(crate) struct PostgresIdentityData {
    database_url: Arc<str>,
    context: EntityRegistryContext,
}

impl PostgresIdentityData {
    pub(crate) fn new(ownership: &OwnershipStore) -> Result<Self, &'static str> {
        let context = ownership.context();
        let context = EntityRegistryContext::new(
            context.tenant_id,
            context.site_id,
            context.actor_id,
            context.purpose.to_string(),
        )
        .map_err(|_| "ownership scope is invalid for identity review")?;
        Ok(Self {
            database_url: Arc::from(ownership.database_url()),
            context,
        })
    }

    async fn workflow(&self) -> Result<IdentityWorkflow, IdentityDataError> {
        IdentityWorkflow::open_local_candidate(&self.database_url, self.context.clone())
            .await
            .map_err(map_workflow_error)
    }

    async fn read_inner(
        &self,
        hypothesis_id: Uuid,
    ) -> Result<Option<IdentitySnapshot>, IdentityDataError> {
        let hypothesis_id = core_id::<HypothesisId>(hypothesis_id)?;
        let result = self.workflow().await?.get_case(hypothesis_id).await;
        match result {
            Ok(case) => Ok(Some(snapshot_from_case(&case, None))),
            Err(IdentityWorkflowError::NotFound) => Ok(None),
            Err(error) => Err(map_workflow_error(error)),
        }
    }

    async fn review_inner(
        &self,
        hypothesis_id: Uuid,
        command: IdentityReviewCommand,
    ) -> Result<IdentitySnapshot, IdentityDataError> {
        let hypothesis_id = core_id::<HypothesisId>(hypothesis_id)?;
        let resolution_id = command.resolution_id;
        let hub_command = IdentityResolutionCommand::new(
            core_id::<ResolutionId>(command.resolution_id)?,
            hypothesis_id,
            core_id::<EventId>(command.resolution_event_id)?,
            hub_outcome(command.outcome, command.candidate_entity_id)?,
            command.reason,
        )
        .map_err(map_workflow_error)?;
        let receipt = self
            .workflow()
            .await?
            .resolve(hub_command)
            .await
            .map_err(map_workflow_error)?;
        Ok(snapshot_from_receipt(
            &receipt,
            IdentityReceiptOperation::Review,
            resolution_id,
        ))
    }

    async fn reverse_inner(
        &self,
        merge_id: Uuid,
        command: ReverseMergeCommand,
    ) -> Result<IdentitySnapshot, IdentityDataError> {
        let split_id = command.split_id;
        let hub_command = IdentityReverseMergeCommand::new(
            core_id::<SplitId>(command.split_id)?,
            core_id::<MergeId>(merge_id)?,
            core_id::<EventId>(command.compensation_event_id)?,
        );
        let receipt = self
            .workflow()
            .await?
            .reverse_merge(hub_command)
            .await
            .map_err(map_workflow_error)?;
        Ok(snapshot_from_receipt(
            &receipt,
            IdentityReceiptOperation::ReverseMerge,
            split_id,
        ))
    }
}

impl IdentityData for PostgresIdentityData {
    fn read(&self, hypothesis_id: Uuid) -> IdentityReadFuture<'_> {
        Box::pin(async move { self.read_inner(hypothesis_id).await })
    }

    fn review(
        &self,
        hypothesis_id: Uuid,
        command: IdentityReviewCommand,
    ) -> IdentityWriteFuture<'_> {
        Box::pin(async move { self.review_inner(hypothesis_id, command).await })
    }

    fn reverse_merge(
        &self,
        merge_id: Uuid,
        command: ReverseMergeCommand,
    ) -> IdentityWriteFuture<'_> {
        Box::pin(async move { self.reverse_inner(merge_id, command).await })
    }
}

trait CoreUuid: Sized {
    fn from_uuid_bytes(bytes: [u8; 16]) -> Result<Self, ()>;
}

macro_rules! core_uuid {
    ($($type:ty),+ $(,)?) => {
        $(
            impl CoreUuid for $type {
                fn from_uuid_bytes(bytes: [u8; 16]) -> Result<Self, ()> {
                    Self::from_bytes(bytes).map_err(|_| ())
                }
            }
        )+
    };
}

core_uuid!(
    ActorId,
    ClaimId,
    EntityId,
    EventId,
    EvidenceSegmentId,
    HypothesisId,
    MergeId,
    ResolutionId,
    SplitId
);

fn core_id<T: CoreUuid>(value: Uuid) -> Result<T, IdentityDataError> {
    T::from_uuid_bytes(*value.as_bytes()).map_err(|()| IdentityDataError::InvalidStoredState)
}

fn hub_outcome(
    outcome: IdentityReviewOutcome,
    candidate_entity_id: Option<Uuid>,
) -> Result<HumanIdentityOutcome, IdentityDataError> {
    match (outcome, candidate_entity_id) {
        (IdentityReviewOutcome::RemainUnresolved, None) => {
            Ok(HumanIdentityOutcome::RemainUnresolved)
        }
        (IdentityReviewOutcome::ConfirmNewEntity, None) => {
            Ok(HumanIdentityOutcome::ConfirmNewEntity)
        }
        (IdentityReviewOutcome::MergeExistingEntity, Some(entity_id)) => {
            Ok(HumanIdentityOutcome::MergeExistingEntity(core_id::<
                EntityId,
            >(
                entity_id
            )?))
        }
        _ => Err(IdentityDataError::InvalidStoredState),
    }
}

fn snapshot_from_receipt(
    receipt: &IdentityReceipt,
    operation: IdentityReceiptOperation,
    record_id: Uuid,
) -> IdentitySnapshot {
    let disposition = match receipt.disposition() {
        IdentityAppendDisposition::Applied => IdentityApplyDisposition::Applied,
        IdentityAppendDisposition::Duplicate => IdentityApplyDisposition::Duplicate,
    };
    snapshot_from_case(
        receipt.case(),
        Some(IdentityReceiptDto {
            operation,
            disposition,
            record_id,
        }),
    )
}

fn snapshot_from_case(
    case: &IdentityCase,
    receipt: Option<IdentityReceiptDto>,
) -> IdentitySnapshot {
    IdentitySnapshot {
        hypothesis: hypothesis_dto(case.hypothesis(), case.hypothesis_recorded_at()),
        resolution: case.resolution().map(resolution_dto),
        merge: case.merge().map(merge_dto),
        split: case.split().map(split_dto),
        receipt,
    }
}

fn hypothesis_dto(
    hypothesis: &engram_core::entity::IdentityHypothesis,
    recorded_at: &chrono::DateTime<chrono::Utc>,
) -> IdentityHypothesisDto {
    IdentityHypothesisDto {
        hypothesis_id: uuid(*hypothesis.hypothesis_id().as_bytes()),
        observed_entity_id: uuid(*hypothesis.observed_entity_id().as_bytes()),
        observation_event_id: uuid(*hypothesis.observation_event_id().as_bytes()),
        proposed_by_actor_id: uuid(*hypothesis.proposed_by_actor_id().as_bytes()),
        status: hypothesis.status().as_str().to_owned(),
        immutable: true,
        recorded_at: format_time(recorded_at),
        candidates: hypothesis
            .candidates()
            .map(|candidate| {
                let (kind, entity_id) = match candidate.candidate() {
                    IdentityCandidate::Known(entity_id) => (
                        IdentityCandidateKind::Entity,
                        Some(uuid(*entity_id.as_bytes())),
                    ),
                    IdentityCandidate::NewEntity => (IdentityCandidateKind::NewEntity, None),
                };
                IdentityCandidateDto {
                    kind,
                    entity_id,
                    probability: candidate.probability(),
                }
            })
            .collect(),
        evidence_segment_ids: hypothesis
            .evidence_segment_ids()
            .map(|id| uuid(*id.as_bytes()))
            .collect(),
    }
}

fn resolution_dto(audit: &IdentityResolutionAudit) -> IdentityResolutionDto {
    let (outcome, candidate_entity_id) = match audit.outcome {
        HumanIdentityOutcome::RemainUnresolved => (IdentityReviewOutcome::RemainUnresolved, None),
        HumanIdentityOutcome::ConfirmNewEntity => (IdentityReviewOutcome::ConfirmNewEntity, None),
        HumanIdentityOutcome::MergeExistingEntity(entity_id) => (
            IdentityReviewOutcome::MergeExistingEntity,
            Some(uuid(*entity_id.as_bytes())),
        ),
    };
    IdentityResolutionDto {
        resolution_id: uuid(*audit.resolution_id.as_bytes()),
        resolution_event_id: uuid(*audit.resolution_event_id.as_bytes()),
        outcome,
        candidate_entity_id,
        reason: audit.reason.clone(),
        actor_id: uuid(*audit.actor_id.as_bytes()),
        recorded_at: format_time(&audit.recorded_at),
    }
}

fn merge_dto(audit: &IdentityMergeAudit) -> EntityMergeDto {
    EntityMergeDto {
        merge_id: uuid(*audit.merge_id.as_bytes()),
        decision_basis: match audit.decision_basis {
            MergeDecisionBasis::Human => IdentityMergeDecisionBasis::Human,
            MergeDecisionBasis::Automatic => IdentityMergeDecisionBasis::Automatic,
        },
        resolution_id: audit.resolution_id.map(|id| uuid(*id.as_bytes())),
        source_entity_ids: audit
            .sources
            .iter()
            .map(|source| uuid(*source.entity_id().as_bytes()))
            .collect(),
        target_entity_id: uuid(*audit.target_entity_id.as_bytes()),
        source_event_id: uuid(*audit.source_event_id.as_bytes()),
        actor_id: uuid(*audit.actor_id.as_bytes()),
        confidence: audit.selected_probability,
        affected_claim_ids: audit
            .affected_claim_ids
            .iter()
            .map(|id| uuid(*id.as_bytes()))
            .collect(),
        recorded_at: format_time(&audit.recorded_at),
    }
}

fn split_dto(audit: &IdentitySplitAudit) -> EntitySplitDto {
    EntitySplitDto {
        split_id: uuid(*audit.split_id.as_bytes()),
        compensates_merge_id: uuid(*audit.compensates_merge_id.as_bytes()),
        source_entity_id: uuid(*audit.source_entity_id.as_bytes()),
        target_entity_ids: audit
            .target_entity_ids
            .iter()
            .map(|id| uuid(*id.as_bytes()))
            .collect(),
        source_event_id: uuid(*audit.source_event_id.as_bytes()),
        actor_id: uuid(*audit.actor_id.as_bytes()),
        affected_claim_ids: audit
            .affected_claim_ids
            .iter()
            .map(|id| uuid(*id.as_bytes()))
            .collect(),
        recorded_at: format_time(&audit.recorded_at),
    }
}

fn uuid(bytes: [u8; 16]) -> Uuid {
    Uuid::from_bytes(bytes)
}

fn format_time(value: &chrono::DateTime<chrono::Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Nanos, true)
}

const fn map_workflow_error(error: IdentityWorkflowError) -> IdentityDataError {
    match error {
        IdentityWorkflowError::NotFound => IdentityDataError::NotFound,
        IdentityWorkflowError::InvalidRequest
        | IdentityWorkflowError::Conflict
        | IdentityWorkflowError::IdempotencyConflict
        | IdentityWorkflowError::AlreadyCompensated => IdentityDataError::Conflict,
        IdentityWorkflowError::InvalidContext
        | IdentityWorkflowError::LocalDatabaseRequired
        | IdentityWorkflowError::Database => IdentityDataError::Unavailable,
        IdentityWorkflowError::InvalidStoredState => IdentityDataError::InvalidStoredState,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IdentityDataError {
    NotFound,
    Conflict,
    Unavailable,
    InvalidStoredState,
}

#[derive(Clone)]
pub(crate) struct IdentityHttpState {
    data: Option<Arc<dyn IdentityData>>,
    capability_hash: Option<[u8; 32]>,
}

impl IdentityHttpState {
    #[must_use]
    pub(crate) const fn disabled() -> Self {
        Self {
            data: None,
            capability_hash: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn configured_without_data(capability: &str) -> Result<Self, &'static str> {
        Self::configured(capability, None)
    }

    pub(crate) fn validate_capability(capability: &str) -> Result<(), &'static str> {
        if valid_local_capability(capability) {
            Ok(())
        } else {
            Err("identity capability must be 32 to 256 printable ASCII bytes")
        }
    }

    pub(crate) fn enabled(
        capability: &str,
        data: Arc<dyn IdentityData>,
    ) -> Result<Self, &'static str> {
        Self::configured(capability, Some(data))
    }

    fn configured(
        capability: &str,
        data: Option<Arc<dyn IdentityData>>,
    ) -> Result<Self, &'static str> {
        Self::validate_capability(capability)?;
        Ok(Self {
            data,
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

pub(crate) fn router(state: IdentityHttpState) -> Router {
    Router::new()
        .route(
            "/v1/identity-hypotheses/{*path}",
            get(get_hypothesis).post(review_hypothesis),
        )
        .route("/v1/entity-merges/{*path}", post(reverse_merge))
        .with_state(state)
        .layer(middleware::from_fn(private_identity_response))
}

async fn get_hypothesis(
    State(state): State<IdentityHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Result<Json<IdentityReviewEnvelope>, IdentityHttpError> {
    let data = authorized_data(&state, &headers)?;
    let hypothesis_id = parse_path_id(uri.path(), "/v1/identity-hypotheses/", "")?;
    let snapshot = data
        .read(hypothesis_id)
        .await
        .map_err(IdentityHttpError::from_data)?
        .ok_or_else(IdentityHttpError::not_found)?;
    Ok(Json(IdentityReviewEnvelope::new(snapshot)))
}

async fn review_hypothesis(
    State(state): State<IdentityHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    body: Bytes,
) -> Result<Json<IdentityReviewEnvelope>, IdentityHttpError> {
    let data = authorized_data(&state, &headers)?;
    let hypothesis_id = parse_path_id(uri.path(), "/v1/identity-hypotheses/", ":review")?;
    let command = decode_review(&body)?;
    let snapshot = data
        .review(hypothesis_id, command)
        .await
        .map_err(IdentityHttpError::from_data)?;
    Ok(Json(IdentityReviewEnvelope::new(snapshot)))
}

async fn reverse_merge(
    State(state): State<IdentityHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    body: Bytes,
) -> Result<Json<IdentityReviewEnvelope>, IdentityHttpError> {
    let data = authorized_data(&state, &headers)?;
    let merge_id = parse_path_id(uri.path(), "/v1/entity-merges/", ":reverse")?;
    let command = decode_reverse(&body)?;
    let snapshot = data
        .reverse_merge(merge_id, command)
        .await
        .map_err(IdentityHttpError::from_data)?;
    Ok(Json(IdentityReviewEnvelope::new(snapshot)))
}

fn authorized_data(
    state: &IdentityHttpState,
    headers: &HeaderMap,
) -> Result<Arc<dyn IdentityData>, IdentityHttpError> {
    let capability = one_capability(headers)?;
    if !state.authorize(capability) {
        return Err(IdentityHttpError::access_denied());
    }
    state
        .data
        .clone()
        .ok_or_else(IdentityHttpError::not_configured)
}

fn one_capability(headers: &HeaderMap) -> Result<&str, IdentityHttpError> {
    let mut values = headers.get_all(IDENTITY_CAPABILITY_HEADER).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(IdentityHttpError::access_denied)?;
    if values.next().is_some() {
        return Err(IdentityHttpError::access_denied());
    }
    Ok(capability)
}

fn parse_path_id(path: &str, prefix: &str, suffix: &str) -> Result<Uuid, IdentityHttpError> {
    let value = path
        .strip_prefix(prefix)
        .and_then(|value| value.strip_suffix(suffix))
        .filter(|value| !value.is_empty() && !value.contains('/'))
        .ok_or_else(IdentityHttpError::invalid)?;
    let id = Uuid::parse_str(value).map_err(|_| IdentityHttpError::invalid())?;
    if !is_uuid_v7(id) || id.hyphenated().to_string() != value {
        return Err(IdentityHttpError::invalid());
    }
    Ok(id)
}

fn decode_review(body: &[u8]) -> Result<IdentityReviewCommand, IdentityHttpError> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(IdentityHttpError::invalid());
    }
    let command: IdentityReviewCommand =
        serde_json::from_slice(body).map_err(|_| IdentityHttpError::invalid())?;
    command.validate()?;
    Ok(command)
}

fn decode_reverse(body: &[u8]) -> Result<ReverseMergeCommand, IdentityHttpError> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(IdentityHttpError::invalid());
    }
    let command: ReverseMergeCommand =
        serde_json::from_slice(body).map_err(|_| IdentityHttpError::invalid())?;
    command.validate()?;
    Ok(command)
}

const fn is_uuid_v7(value: Uuid) -> bool {
    let bytes = value.as_bytes();
    bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityReviewCommand {
    resolution_id: Uuid,
    resolution_event_id: Uuid,
    outcome: IdentityReviewOutcome,
    candidate_entity_id: Option<Uuid>,
    reason: String,
}

impl IdentityReviewCommand {
    fn validate(&self) -> Result<(), IdentityHttpError> {
        if !is_uuid_v7(self.resolution_id)
            || !is_uuid_v7(self.resolution_event_id)
            || self.reason.is_empty()
            || self.reason.len() > MAX_REASON_BYTES
            || self.reason.trim() != self.reason
            || self.reason.contains('\0')
        {
            return Err(IdentityHttpError::invalid());
        }
        match (self.outcome, self.candidate_entity_id) {
            (IdentityReviewOutcome::MergeExistingEntity, Some(id)) if is_uuid_v7(id) => Ok(()),
            (
                IdentityReviewOutcome::RemainUnresolved | IdentityReviewOutcome::ConfirmNewEntity,
                None,
            ) => Ok(()),
            _ => Err(IdentityHttpError::invalid()),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityReviewOutcome {
    RemainUnresolved,
    ConfirmNewEntity,
    MergeExistingEntity,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReverseMergeCommand {
    split_id: Uuid,
    compensation_event_id: Uuid,
}

impl ReverseMergeCommand {
    fn validate(self) -> Result<(), IdentityHttpError> {
        if is_uuid_v7(self.split_id) && is_uuid_v7(self.compensation_event_id) {
            Ok(())
        } else {
            Err(IdentityHttpError::invalid())
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IdentityReviewEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    hypothesis: IdentityHypothesisDto,
    resolution: Option<IdentityResolutionDto>,
    merge: Option<EntityMergeDto>,
    split: Option<EntitySplitDto>,
    receipt: Option<IdentityReceiptDto>,
}

impl IdentityReviewEnvelope {
    fn new(snapshot: IdentitySnapshot) -> Self {
        Self {
            contract_version: CONTRACT_VERSION,
            authority_evaluated: false,
            access_profile: ACCESS_PROFILE,
            hypothesis: snapshot.hypothesis,
            resolution: snapshot.resolution,
            merge: snapshot.merge,
            split: snapshot.split,
            receipt: snapshot.receipt,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct IdentitySnapshot {
    hypothesis: IdentityHypothesisDto,
    resolution: Option<IdentityResolutionDto>,
    merge: Option<EntityMergeDto>,
    split: Option<EntitySplitDto>,
    receipt: Option<IdentityReceiptDto>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct IdentityHypothesisDto {
    hypothesis_id: Uuid,
    observed_entity_id: Uuid,
    observation_event_id: Uuid,
    proposed_by_actor_id: Uuid,
    status: String,
    immutable: bool,
    recorded_at: String,
    candidates: Vec<IdentityCandidateDto>,
    evidence_segment_ids: Vec<Uuid>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct IdentityCandidateDto {
    kind: IdentityCandidateKind,
    entity_id: Option<Uuid>,
    probability: f64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityCandidateKind {
    Entity,
    NewEntity,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct IdentityResolutionDto {
    resolution_id: Uuid,
    resolution_event_id: Uuid,
    outcome: IdentityReviewOutcome,
    candidate_entity_id: Option<Uuid>,
    reason: String,
    actor_id: Uuid,
    recorded_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EntityMergeDto {
    merge_id: Uuid,
    decision_basis: IdentityMergeDecisionBasis,
    resolution_id: Option<Uuid>,
    source_entity_ids: Vec<Uuid>,
    target_entity_id: Uuid,
    source_event_id: Uuid,
    actor_id: Uuid,
    confidence: f64,
    affected_claim_ids: Vec<Uuid>,
    recorded_at: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityMergeDecisionBasis {
    Human,
    Automatic,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EntitySplitDto {
    split_id: Uuid,
    compensates_merge_id: Uuid,
    source_entity_id: Uuid,
    target_entity_ids: Vec<Uuid>,
    source_event_id: Uuid,
    actor_id: Uuid,
    affected_claim_ids: Vec<Uuid>,
    recorded_at: String,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct IdentityReceiptDto {
    operation: IdentityReceiptOperation,
    disposition: IdentityApplyDisposition,
    record_id: Uuid,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityReceiptOperation {
    Review,
    ReverseMerge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(crate) enum IdentityApplyDisposition {
    Applied,
    Duplicate,
}

async fn private_identity_response(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        VARY,
        HeaderValue::from_static("X-Engram-Identity-Capability"),
    );
    response
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    retryable: bool,
    trace_id: Option<String>,
    related_object_ids: Vec<String>,
    reason_code: Option<String>,
    suggested_recovery: &'static str,
}

struct IdentityHttpError {
    status: StatusCode,
    body: Box<ErrorEnvelope>,
}

impl IdentityHttpError {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
        retryable: bool,
        suggested_recovery: &'static str,
    ) -> Self {
        Self {
            status,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code,
                    message,
                    retryable,
                    trace_id: None,
                    related_object_ids: Vec::new(),
                    reason_code: None,
                    suggested_recovery,
                },
            }),
        }
    }

    fn invalid() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_INVALID_ARGUMENT",
            "identity request is invalid",
            false,
            "Correct the request and retry.",
        )
    }

    fn access_denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_IDENTITY_ACCESS_DENIED",
            "identity review access was denied",
            false,
            "Present the configured local identity capability.",
        )
    }

    fn not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "identity review data is not configured",
            false,
            "Configure the accepted Hub identity adapter and restart.",
        )
    }

    fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_NOT_FOUND",
            "identity record is unavailable in the current scope",
            false,
            "Check the scoped identity and retry.",
        )
    }

    fn from_data(error: IdentityDataError) -> Self {
        match error {
            IdentityDataError::NotFound => Self::not_found(),
            IdentityDataError::Conflict => Self::new(
                StatusCode::CONFLICT,
                "ENGRAM_IDENTITY_CONFLICT",
                "identity review conflicts with current history",
                false,
                "Reload the identity hypothesis and make an explicit new decision.",
            ),
            IdentityDataError::Unavailable => Self::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "ENGRAM_IDENTITY_UNAVAILABLE",
                "identity review is temporarily unavailable",
                true,
                "Retry after the local identity store recovers.",
            ),
            IdentityDataError::InvalidStoredState => Self::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ENGRAM_INTERNAL",
                "identity durable state is invalid",
                false,
                "Inspect the local identity history before retrying.",
            ),
        }
    }
}

impl IntoResponse for IdentityHttpError {
    fn into_response(self) -> Response {
        (self.status, Json(*self.body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use chrono::{DateTime, Utc};
    use engram_core::entity::{
        EntityStatus, IdentityCandidateProbability, IdentityHypothesis, IdentityHypothesisStatus,
        MergeSource, ProbabilityTolerance,
    };
    use serde_json::{json, Value};
    use tower::ServiceExt as _;

    use super::*;

    const CAPABILITY: &str = "local-identity-capability-0123456789abcdef";
    const MEMORY_CAPABILITY: &str = "local-memory-capability-0123456789abcdef";
    const HYPOTHESIS_ID: &str = "01950000-0000-7000-8000-000000000901";
    const OBSERVED_ENTITY_ID: &str = "01950000-0000-7000-8000-000000000902";
    const CANDIDATE_ENTITY_ID: &str = "01950000-0000-7000-8000-000000000903";
    const MERGE_ID: &str = "01950000-0000-7000-8000-000000000904";
    const RESOLUTION_ID: &str = "01950000-0000-7000-8000-000000000905";
    const RESOLUTION_EVENT_ID: &str = "01950000-0000-7000-8000-000000000906";
    const SPLIT_ID: &str = "01950000-0000-7000-8000-000000000907";
    const COMPENSATION_EVENT_ID: &str = "01950000-0000-7000-8000-000000000908";

    #[test]
    fn hub_audits_map_to_locked_http_fields() {
        let recorded_at = DateTime::parse_from_rfc3339("2026-08-12T01:02:03.000000004Z")
            .unwrap()
            .with_timezone(&Utc);
        let hypothesis = IdentityHypothesis::new(
            core(1),
            core(2),
            core(3),
            core(4),
            IdentityHypothesisStatus::Unresolved,
            vec![
                IdentityCandidateProbability::new(IdentityCandidate::Known(core(5)), 0.61).unwrap(),
                IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 0.39).unwrap(),
            ],
            vec![core(6)],
            ProbabilityTolerance::new(0.0).unwrap(),
        )
        .unwrap();
        let hypothesis = serde_json::to_value(hypothesis_dto(&hypothesis, &recorded_at)).unwrap();
        assert_eq!(hypothesis["status"], "UNRESOLVED");
        assert_eq!(hypothesis["immutable"], true);
        assert_eq!(hypothesis["recorded_at"], "2026-08-12T01:02:03.000000004Z");
        assert_eq!(hypothesis["candidates"][0]["kind"], "ENTITY");
        assert_eq!(hypothesis["candidates"][0]["entity_id"], id(5).to_string());
        assert_eq!(hypothesis["candidates"][0]["probability"], 0.61);
        assert_eq!(hypothesis["candidates"][1]["kind"], "NEW_ENTITY");
        assert_eq!(hypothesis["candidates"][1]["entity_id"], Value::Null);
        assert_eq!(hypothesis["evidence_segment_ids"][0], id(6).to_string());

        let resolution = IdentityResolutionAudit {
            resolution_id: core(7),
            resolution_event_id: core(8),
            actor_id: core(9),
            outcome: HumanIdentityOutcome::MergeExistingEntity(core(5)),
            selected_entity_id: Some(core(5)),
            selected_probability: Some(0.61),
            reason: "Human confirmed the serial marking".to_owned(),
            recorded_at,
        };
        let resolution = serde_json::to_value(resolution_dto(&resolution)).unwrap();
        assert_eq!(resolution["outcome"], "MERGE_EXISTING_ENTITY");
        assert_eq!(resolution["candidate_entity_id"], id(5).to_string());
        assert_eq!(resolution["reason"], "Human confirmed the serial marking");

        let merge = IdentityMergeAudit {
            merge_id: core(10),
            decision_basis: MergeDecisionBasis::Human,
            resolution_id: Some(core(7)),
            sources: vec![MergeSource::new(core(3), EntityStatus::Unresolved).unwrap()],
            target_entity_id: core(5),
            source_event_id: core(11),
            actor_id: core(9),
            selected_probability: 0.61,
            evidence_segment_ids: vec![core(6)],
            affected_claim_ids: vec![core(12)],
            recorded_at,
        };
        let human = serde_json::to_value(merge_dto(&merge)).unwrap();
        assert_eq!(human["decision_basis"], "HUMAN");
        assert_eq!(human["resolution_id"], id(7).to_string());
        assert_eq!(human["source_entity_ids"][0], id(3).to_string());
        assert_eq!(human["confidence"], 0.61);
        assert_eq!(human["affected_claim_ids"][0], id(12).to_string());

        let automatic = IdentityMergeAudit {
            decision_basis: MergeDecisionBasis::Automatic,
            resolution_id: None,
            ..merge.clone()
        };
        let automatic = serde_json::to_value(merge_dto(&automatic)).unwrap();
        assert_eq!(automatic["decision_basis"], "AUTOMATIC");
        assert_eq!(automatic["resolution_id"], Value::Null);

        let split = IdentitySplitAudit {
            split_id: core(13),
            compensates_merge_id: core(10),
            source_entity_id: core(5),
            target_entity_ids: vec![core(3)],
            source_event_id: core(14),
            actor_id: core(9),
            confidence: 0.61,
            evidence_segment_ids: vec![core(15)],
            affected_claim_ids: vec![core(12)],
            recorded_at,
        };
        let split = serde_json::to_value(split_dto(&split)).unwrap();
        assert_eq!(split["compensates_merge_id"], id(10).to_string());
        assert_eq!(split["source_entity_id"], id(5).to_string());
        assert_eq!(split["target_entity_ids"][0], id(3).to_string());
        assert_eq!(split["affected_claim_ids"][0], id(12).to_string());
    }

    #[test]
    fn hub_command_and_failure_mapping_is_stable() {
        assert_eq!(
            hub_outcome(IdentityReviewOutcome::RemainUnresolved, None).unwrap(),
            HumanIdentityOutcome::RemainUnresolved
        );
        assert_eq!(
            hub_outcome(IdentityReviewOutcome::ConfirmNewEntity, None).unwrap(),
            HumanIdentityOutcome::ConfirmNewEntity
        );
        assert_eq!(
            hub_outcome(IdentityReviewOutcome::MergeExistingEntity, Some(id(5))).unwrap(),
            HumanIdentityOutcome::MergeExistingEntity(core(5))
        );
        assert_eq!(
            hub_outcome(IdentityReviewOutcome::MergeExistingEntity, None),
            Err(IdentityDataError::InvalidStoredState)
        );
        assert_eq!(
            map_workflow_error(IdentityWorkflowError::NotFound),
            IdentityDataError::NotFound
        );
        assert_eq!(
            map_workflow_error(IdentityWorkflowError::IdempotencyConflict),
            IdentityDataError::Conflict
        );
        assert_eq!(
            map_workflow_error(IdentityWorkflowError::Database),
            IdentityDataError::Unavailable
        );
        assert_eq!(
            map_workflow_error(IdentityWorkflowError::InvalidStoredState),
            IdentityDataError::InvalidStoredState
        );
    }

    #[tokio::test]
    async fn capability_precedes_path_and_body_disclosure() {
        let app = test_router();
        for request in [
            Request::builder()
                .method("POST")
                .uri("/v1/identity-hypotheses/not-a-uuid:review")
                .body(Body::from("not-json"))
                .unwrap(),
            Request::builder()
                .uri("/v1/identity-hypotheses/not-a-uuid")
                .header("x-engram-memory-capability", MEMORY_CAPABILITY)
                .body(Body::empty())
                .unwrap(),
        ] {
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            assert_eq!(
                json_body(response).await["error"]["code"],
                "ENGRAM_IDENTITY_ACCESS_DENIED"
            );
        }

        let disclosed = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/identity-hypotheses/not-a-uuid:review")
                    .header(IDENTITY_CAPABILITY_HEADER, CAPABILITY)
                    .body(Body::from("not-json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(disclosed.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn get_exposes_immutable_hypothesis_candidates_new_entity_and_evidence() {
        let response = test_router()
            .oneshot(authorized_get(HYPOTHESIS_ID))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_private(&response);
        let body = json_body(response).await;
        assert_eq!(body["contract_version"], CONTRACT_VERSION);
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(body["access_profile"], ACCESS_PROFILE);
        assert_eq!(body["hypothesis"]["immutable"], true);
        assert_eq!(body["hypothesis"]["status"], "UNRESOLVED");
        assert_eq!(
            body["hypothesis"]["candidates"],
            json!([
                {
                    "kind": "ENTITY",
                    "entity_id": CANDIDATE_ENTITY_ID,
                    "probability": 0.61
                },
                {"kind": "NEW_ENTITY", "entity_id": null, "probability": 0.39}
            ])
        );
        assert_eq!(
            body["hypothesis"]["evidence_segment_ids"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(body["resolution"], Value::Null);
        assert_eq!(body["merge"], Value::Null);
        assert_eq!(body["split"], Value::Null);
        assert_eq!(body["receipt"], Value::Null);
    }

    #[tokio::test]
    async fn get_preserves_compensated_automatic_merge_history() {
        let response = test_router_with_snapshot(compensated_automatic_merge_snapshot())
            .oneshot(authorized_get(HYPOTHESIS_ID))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = json_body(response).await;
        assert_eq!(body["resolution"], Value::Null);
        assert_eq!(body["merge"]["decision_basis"], "AUTOMATIC");
        assert_eq!(body["merge"]["resolution_id"], Value::Null);
        assert_eq!(body["split"]["split_id"], SPLIT_ID);
        assert_eq!(body["split"]["compensates_merge_id"], MERGE_ID);
        assert_eq!(body["receipt"], Value::Null);
    }

    #[tokio::test]
    async fn remain_unresolved_review_returns_applied_then_duplicate_receipt() {
        let app = test_router();
        let body = json!({
            "resolution_id": RESOLUTION_ID,
            "resolution_event_id": RESOLUTION_EVENT_ID,
            "outcome": "REMAIN_UNRESOLVED",
            "candidate_entity_id": null,
            "reason": "Twin objects remain visually indistinguishable"
        });
        for expected in ["APPLIED", "DUPLICATE"] {
            let response = app
                .clone()
                .oneshot(authorized_post(
                    &format!("/v1/identity-hypotheses/{HYPOTHESIS_ID}:review"),
                    &body,
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let response_body = json_body(response).await;
            assert_eq!(response_body["receipt"]["disposition"], expected);
            assert_eq!(response_body["receipt"]["operation"], "REVIEW");
            assert_eq!(response_body["resolution"]["outcome"], "REMAIN_UNRESOLVED");
            assert_eq!(
                response_body["hypothesis"]["candidates"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );
        }
    }

    #[tokio::test]
    async fn review_body_enforces_uuid_outcome_candidate_and_reason_shape() {
        let app = test_router();
        let valid = json!({
            "resolution_id": RESOLUTION_ID,
            "resolution_event_id": RESOLUTION_EVENT_ID,
            "outcome": "MERGE_EXISTING_ENTITY",
            "candidate_entity_id": CANDIDATE_ENTITY_ID,
            "reason": "Human confirmed the serial marking"
        });
        let mut invalid = Vec::new();
        for (field, value) in [
            ("resolution_id", json!(Uuid::nil())),
            ("resolution_event_id", json!(Uuid::nil())),
            ("candidate_entity_id", Value::Null),
            ("reason", json!("")),
            ("reason", json!(" surrounding whitespace ")),
            ("reason", json!("x".repeat(MAX_REASON_BYTES + 1))),
        ] {
            let mut body = valid.clone();
            body[field] = value;
            invalid.push(body);
        }
        let mut missing_merge_candidate = valid.clone();
        missing_merge_candidate
            .as_object_mut()
            .unwrap()
            .remove("candidate_entity_id");
        invalid.push(missing_merge_candidate);
        let mut unknown = valid.clone();
        unknown["unexpected"] = json!(true);
        invalid.push(unknown);
        for (outcome, candidate) in [
            ("REMAIN_UNRESOLVED", json!(CANDIDATE_ENTITY_ID)),
            ("CONFIRM_NEW_ENTITY", json!(CANDIDATE_ENTITY_ID)),
        ] {
            let mut body = valid.clone();
            body["outcome"] = json!(outcome);
            body["candidate_entity_id"] = candidate;
            invalid.push(body);
        }

        for outcome in ["REMAIN_UNRESOLVED", "CONFIRM_NEW_ENTITY"] {
            let mut body = valid.clone();
            body["outcome"] = json!(outcome);
            body.as_object_mut().unwrap().remove("candidate_entity_id");
            let response = test_router()
                .oneshot(authorized_post(
                    &format!("/v1/identity-hypotheses/{HYPOTHESIS_ID}:review"),
                    &body,
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }

        for body in invalid {
            let response = app
                .clone()
                .oneshot(authorized_post(
                    &format!("/v1/identity-hypotheses/{HYPOTHESIS_ID}:review"),
                    &body,
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            assert_eq!(
                json_body(response).await["error"]["code"],
                "ENGRAM_INVALID_ARGUMENT"
            );
        }
    }

    #[tokio::test]
    async fn reverse_merge_returns_applied_then_duplicate_split_receipt() {
        let app = test_router_with_snapshot(human_merge_snapshot());
        let body = json!({
            "split_id": SPLIT_ID,
            "compensation_event_id": COMPENSATION_EVENT_ID
        });
        for expected in ["APPLIED", "DUPLICATE"] {
            let response = app
                .clone()
                .oneshot(authorized_post(
                    &format!("/v1/entity-merges/{MERGE_ID}:reverse"),
                    &body,
                ))
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let response_body = json_body(response).await;
            assert_eq!(response_body["receipt"]["disposition"], expected);
            assert_eq!(response_body["receipt"]["operation"], "REVERSE_MERGE");
            assert_eq!(response_body["split"]["split_id"], SPLIT_ID);
            assert_eq!(response_body["split"]["compensates_merge_id"], MERGE_ID);
            assert_eq!(response_body["merge"]["merge_id"], MERGE_ID);
            assert_eq!(response_body["merge"]["decision_basis"], "HUMAN");
            assert_eq!(response_body["merge"]["resolution_id"], RESOLUTION_ID);
        }

        let conflicting = app
            .oneshot(authorized_post(
                &format!("/v1/entity-merges/{MERGE_ID}:reverse"),
                &json!({
                    "split_id": "01950000-0000-7000-8000-000000000909",
                    "compensation_event_id": COMPENSATION_EVENT_ID
                }),
            ))
            .await
            .unwrap();
        assert_eq!(conflicting.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn reverse_merge_rejects_absent_and_automatic_policy_merges() {
        let absent = test_router()
            .oneshot(authorized_post(
                &format!("/v1/entity-merges/{MERGE_ID}:reverse"),
                &json!({
                    "split_id": SPLIT_ID,
                    "compensation_event_id": COMPENSATION_EVENT_ID
                }),
            ))
            .await
            .unwrap();
        assert_eq!(absent.status(), StatusCode::NOT_FOUND);

        let automatic = test_router_with_snapshot(automatic_merge_snapshot())
            .oneshot(authorized_post(
                &format!("/v1/entity-merges/{MERGE_ID}:reverse"),
                &json!({
                    "split_id": SPLIT_ID,
                    "compensation_event_id": COMPENSATION_EVENT_ID
                }),
            ))
            .await
            .unwrap();
        assert_eq!(automatic.status(), StatusCode::CONFLICT);
        assert_eq!(
            json_body(automatic).await["error"]["code"],
            "ENGRAM_IDENTITY_CONFLICT"
        );
    }

    #[tokio::test]
    async fn merge_review_rejects_entity_absent_from_immutable_candidates() {
        let app = test_router();
        let response = app
            .clone()
            .oneshot(authorized_post(
                &format!("/v1/identity-hypotheses/{HYPOTHESIS_ID}:review"),
                &json!({
                    "resolution_id": RESOLUTION_ID,
                    "resolution_event_id": RESOLUTION_EVENT_ID,
                    "outcome": "MERGE_EXISTING_ENTITY",
                    "reason": "Human selected an entity that was not proposed",
                    "candidate_entity_id": id(99)
                }),
            ))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);

        let unchanged = app.oneshot(authorized_get(HYPOTHESIS_ID)).await.unwrap();
        assert_eq!(unchanged.status(), StatusCode::OK);
        let body = json_body(unchanged).await;
        assert_eq!(body["resolution"], Value::Null);
        assert_eq!(body["merge"], Value::Null);
        assert_eq!(body["receipt"], Value::Null);
    }

    #[tokio::test]
    async fn configured_without_data_discloses_configuration_only_after_capability() {
        let state = IdentityHttpState::configured_without_data(CAPABILITY).unwrap();
        let app = router(state);
        let denied = app
            .clone()
            .oneshot(authorized_get_with_capability(
                HYPOTHESIS_ID,
                MEMORY_CAPABILITY,
            ))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);

        let unavailable = app.oneshot(authorized_get(HYPOTHESIS_ID)).await.unwrap();
        assert_eq!(unavailable.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            json_body(unavailable).await["error"]["code"],
            "ENGRAM_NOT_CONFIGURED"
        );
    }

    #[test]
    fn identity_capability_configuration_is_bounded_and_independent() {
        assert!(IdentityHttpState::configured_without_data(CAPABILITY).is_ok());
        assert!(IdentityHttpState::configured_without_data(MEMORY_CAPABILITY).is_ok());
        for invalid in ["", "too-short", "contains a space capability 123456789"] {
            assert!(IdentityHttpState::configured_without_data(invalid).is_err());
        }
        assert_ne!(CAPABILITY, MEMORY_CAPABILITY);
    }

    fn test_router() -> Router {
        test_router_with_snapshot(fixture_snapshot())
    }

    fn test_router_with_snapshot(snapshot: IdentitySnapshot) -> Router {
        router(
            IdentityHttpState::enabled(CAPABILITY, Arc::new(FixtureIdentityData::new(snapshot)))
                .unwrap(),
        )
    }

    fn authorized_get(id: &str) -> Request<Body> {
        authorized_get_with_capability(id, CAPABILITY)
    }

    fn authorized_get_with_capability(id: &str, capability: &str) -> Request<Body> {
        Request::builder()
            .uri(format!("/v1/identity-hypotheses/{id}"))
            .header(IDENTITY_CAPABILITY_HEADER, capability)
            .body(Body::empty())
            .unwrap()
    }

    fn authorized_post(uri: &str, body: &Value) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header(IDENTITY_CAPABILITY_HEADER, CAPABILITY)
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    fn assert_private(response: &Response) {
        assert_eq!(
            response.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            response.headers().get(VARY),
            Some(&HeaderValue::from_static("X-Engram-Identity-Capability"))
        );
    }

    struct FixtureIdentityData {
        state: Mutex<FixtureState>,
    }

    struct FixtureState {
        snapshot: IdentitySnapshot,
        review: Option<IdentityReviewCommand>,
        reversal: Option<ReverseMergeCommand>,
    }

    impl FixtureIdentityData {
        fn new(snapshot: IdentitySnapshot) -> Self {
            Self {
                state: Mutex::new(FixtureState {
                    snapshot,
                    review: None,
                    reversal: None,
                }),
            }
        }
    }

    impl IdentityData for FixtureIdentityData {
        fn read(&self, hypothesis_id: Uuid) -> IdentityReadFuture<'_> {
            Box::pin(async move {
                let state = self
                    .state
                    .lock()
                    .map_err(|_| IdentityDataError::Unavailable)?;
                if state.snapshot.hypothesis.hypothesis_id == hypothesis_id {
                    Ok(Some(state.snapshot.clone()))
                } else {
                    Ok(None)
                }
            })
        }

        fn review(
            &self,
            hypothesis_id: Uuid,
            command: IdentityReviewCommand,
        ) -> IdentityWriteFuture<'_> {
            Box::pin(async move {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| IdentityDataError::Unavailable)?;
                if state.snapshot.hypothesis.hypothesis_id != hypothesis_id {
                    return Err(IdentityDataError::NotFound);
                }
                if command.outcome == IdentityReviewOutcome::MergeExistingEntity {
                    let candidate_entity_id = command
                        .candidate_entity_id
                        .ok_or(IdentityDataError::InvalidStoredState)?;
                    if !state
                        .snapshot
                        .hypothesis
                        .candidates
                        .iter()
                        .any(|candidate| {
                            candidate.entity_id == Some(candidate_entity_id)
                                && matches!(candidate.kind, IdentityCandidateKind::Entity)
                        })
                    {
                        return Err(IdentityDataError::Conflict);
                    }
                }
                let disposition = match state.review.as_ref() {
                    None => IdentityApplyDisposition::Applied,
                    Some(existing) if existing == &command => IdentityApplyDisposition::Duplicate,
                    Some(_) => return Err(IdentityDataError::Conflict),
                };
                state.review = Some(command.clone());
                state.snapshot.resolution = Some(IdentityResolutionDto {
                    resolution_id: command.resolution_id,
                    resolution_event_id: command.resolution_event_id,
                    outcome: command.outcome,
                    candidate_entity_id: command.candidate_entity_id,
                    reason: command.reason,
                    actor_id: id(15),
                    recorded_at: "2026-08-12T01:02:03.000000004Z".to_owned(),
                });
                state.snapshot.merge = match command.outcome {
                    IdentityReviewOutcome::MergeExistingEntity => {
                        Some(human_merge(command.resolution_id))
                    }
                    IdentityReviewOutcome::RemainUnresolved
                    | IdentityReviewOutcome::ConfirmNewEntity => None,
                };
                state.snapshot.receipt = Some(IdentityReceiptDto {
                    operation: IdentityReceiptOperation::Review,
                    disposition,
                    record_id: command.resolution_id,
                });
                Ok(state.snapshot.clone())
            })
        }

        fn reverse_merge(
            &self,
            merge_id: Uuid,
            command: ReverseMergeCommand,
        ) -> IdentityWriteFuture<'_> {
            Box::pin(async move {
                let mut state = self
                    .state
                    .lock()
                    .map_err(|_| IdentityDataError::Unavailable)?;
                let Some(merge) = state.snapshot.merge.as_ref() else {
                    return Err(IdentityDataError::NotFound);
                };
                if merge.merge_id != merge_id {
                    return Err(IdentityDataError::NotFound);
                }
                if merge.decision_basis != IdentityMergeDecisionBasis::Human
                    || merge.resolution_id
                        != state
                            .snapshot
                            .resolution
                            .as_ref()
                            .map(|value| value.resolution_id)
                {
                    return Err(IdentityDataError::Conflict);
                }
                let disposition = match state.reversal {
                    None => IdentityApplyDisposition::Applied,
                    Some(existing) if existing == command => IdentityApplyDisposition::Duplicate,
                    Some(_) => return Err(IdentityDataError::Conflict),
                };
                state.reversal = Some(command);
                let merge = state.snapshot.merge.as_ref().unwrap().clone();
                state.snapshot.split = Some(EntitySplitDto {
                    split_id: command.split_id,
                    compensates_merge_id: merge_id,
                    source_entity_id: merge.target_entity_id,
                    target_entity_ids: merge.source_entity_ids,
                    source_event_id: command.compensation_event_id,
                    actor_id: id(15),
                    affected_claim_ids: merge.affected_claim_ids,
                    recorded_at: "2026-08-12T02:03:04.000000005Z".to_owned(),
                });
                state.snapshot.receipt = Some(IdentityReceiptDto {
                    operation: IdentityReceiptOperation::ReverseMerge,
                    disposition,
                    record_id: command.split_id,
                });
                Ok(state.snapshot.clone())
            })
        }
    }

    fn fixture_snapshot() -> IdentitySnapshot {
        IdentitySnapshot {
            hypothesis: IdentityHypothesisDto {
                hypothesis_id: uuid(HYPOTHESIS_ID),
                observed_entity_id: uuid(OBSERVED_ENTITY_ID),
                observation_event_id: id(11),
                proposed_by_actor_id: id(12),
                status: "UNRESOLVED".to_owned(),
                immutable: true,
                recorded_at: "2026-08-11T01:02:03.000000004Z".to_owned(),
                candidates: vec![
                    IdentityCandidateDto {
                        kind: IdentityCandidateKind::Entity,
                        entity_id: Some(uuid(CANDIDATE_ENTITY_ID)),
                        probability: 0.61,
                    },
                    IdentityCandidateDto {
                        kind: IdentityCandidateKind::NewEntity,
                        entity_id: None,
                        probability: 0.39,
                    },
                ],
                evidence_segment_ids: vec![id(13), id(14)],
            },
            resolution: None,
            merge: None,
            split: None,
            receipt: None,
        }
    }

    fn human_merge_snapshot() -> IdentitySnapshot {
        let mut snapshot = fixture_snapshot();
        snapshot.resolution = Some(fixture_resolution());
        snapshot.merge = Some(human_merge(uuid(RESOLUTION_ID)));
        snapshot
    }

    fn automatic_merge_snapshot() -> IdentitySnapshot {
        let mut snapshot = fixture_snapshot();
        let mut merge = human_merge(uuid(RESOLUTION_ID));
        merge.decision_basis = IdentityMergeDecisionBasis::Automatic;
        merge.resolution_id = None;
        snapshot.merge = Some(merge);
        snapshot
    }

    fn compensated_automatic_merge_snapshot() -> IdentitySnapshot {
        let mut snapshot = automatic_merge_snapshot();
        let merge = snapshot.merge.as_ref().unwrap();
        snapshot.split = Some(EntitySplitDto {
            split_id: uuid(SPLIT_ID),
            compensates_merge_id: merge.merge_id,
            source_entity_id: merge.target_entity_id,
            target_entity_ids: merge.source_entity_ids.clone(),
            source_event_id: uuid(COMPENSATION_EVENT_ID),
            actor_id: id(15),
            affected_claim_ids: merge.affected_claim_ids.clone(),
            recorded_at: "2026-08-12T02:03:04.000000005Z".to_owned(),
        });
        snapshot
    }

    fn fixture_resolution() -> IdentityResolutionDto {
        IdentityResolutionDto {
            resolution_id: uuid(RESOLUTION_ID),
            resolution_event_id: uuid(RESOLUTION_EVENT_ID),
            outcome: IdentityReviewOutcome::MergeExistingEntity,
            candidate_entity_id: Some(uuid(CANDIDATE_ENTITY_ID)),
            reason: "Human confirmed the serial marking".to_owned(),
            actor_id: id(15),
            recorded_at: "2026-08-12T01:02:03.000000004Z".to_owned(),
        }
    }

    fn human_merge(resolution_id: Uuid) -> EntityMergeDto {
        EntityMergeDto {
            merge_id: uuid(MERGE_ID),
            decision_basis: IdentityMergeDecisionBasis::Human,
            resolution_id: Some(resolution_id),
            source_entity_ids: vec![uuid(OBSERVED_ENTITY_ID)],
            target_entity_id: uuid(CANDIDATE_ENTITY_ID),
            source_event_id: id(16),
            actor_id: id(17),
            confidence: 0.61,
            affected_claim_ids: vec![id(18)],
            recorded_at: "2026-08-11T02:03:04.000000005Z".to_owned(),
        }
    }

    fn id(tail: u8) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[0] = 1;
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = tail;
        Uuid::from_bytes(bytes)
    }

    fn core<T: CoreUuid>(tail: u8) -> T {
        core_id(id(tail)).expect("test UUIDv7 must map to a core identifier")
    }

    fn uuid(value: &str) -> Uuid {
        Uuid::parse_str(value).unwrap()
    }
}
