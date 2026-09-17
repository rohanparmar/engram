//! Supervisor proposals carry no trusted qualification or execution authority.
use super::{
    codec, hex_digest, json_response, one_header, MissionApiError, MissionApiState, Session,
    MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES,
};
use axum::body::to_bytes;
use axum::extract::{OriginalUri, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Extension;
use engram_core::demo::{self, ErrorCode, ProcessRole};
use engram_mission::valid_name;
use prost::Message;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use uuid::Uuid;

fn mission(
    state: &MissionApiState,
    session: &Session,
    uri: &axum::http::Uri,
) -> Result<(Uuid, String), MissionApiError> {
    if session.role != ProcessRole::Supervisor || state.0.planning.is_none() {
        return Err(MissionApiError::denied());
    }
    let id = Uuid::from_slice(&state.0.scope.mission_id).map_err(|_| MissionApiError::invalid())?;
    let suffix = uri
        .path()
        .strip_prefix(&format!("/v0/swarm/missions/{id}/"))
        .ok_or_else(MissionApiError::denied)?;
    Ok((id, suffix.to_owned()))
}

pub(super) async fn mutation(
    State(state): State<MissionApiState>,
    Extension(session): Extension<Arc<Session>>,
    OriginalUri(uri): OriginalUri,
    request: Request,
) -> Result<Response, MissionApiError> {
    let (_, operation) = mission(&state, &session, &uri)?;
    if uri.query().is_some()
        || one_header(request.headers(), "content-type") != Some("application/json")
    {
        return Err(MissionApiError::invalid());
    }
    let key = one_header(request.headers(), "idempotency-key")
        .filter(|key| valid_name(key))
        .ok_or_else(MissionApiError::invalid)?
        .to_owned();
    let bytes = to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| MissionApiError::invalid())?;
    let intent: demo::ConstructionPlanIntent = codec::decode(&bytes)?;
    if intent.mission_id != state.0.scope.mission_id || intent.idempotency_key != key {
        return Err(MissionApiError::invalid());
    }
    let digest = Sha256::digest(intent.encode_to_vec());
    let nominal = state
        .0
        .planning
        .as_ref()
        .ok_or_else(MissionApiError::denied)?;
    let mut owner = state.0.owner.lock().await;
    owner.check_scope(&session.actor, &state.0.scope).await?;
    if operation == "plans:propose" {
        let proposed_plan = owner.preview_plan(&session.actor, &intent, nominal).await?;
        let candidate = demo::ConstructionPlanCandidate {
            scope: Some(state.0.scope.clone()),
            intent_sha256: digest.to_vec(),
            proposed_plan: Some(proposed_plan),
        };
        Ok(json_response(
            StatusCode::OK,
            codec::encode(&candidate, MAX_RESPONSE_BYTES)?,
        ))
    } else {
        let hash = operation
            .strip_prefix("plans/")
            .and_then(|value| value.strip_suffix(":accept"))
            .filter(|value| hex_digest(value))
            .ok_or_else(MissionApiError::invalid)?;
        if hash != format!("{digest:x}") {
            return Err(MissionApiError::invalid());
        }
        let receipt = owner.accept_plan(&session.actor, &intent, nominal).await?;
        Ok(json_response(
            StatusCode::ACCEPTED,
            codec::encode(&receipt, MAX_RESPONSE_BYTES)?,
        ))
    }
}

pub(super) async fn context(
    State(state): State<MissionApiState>,
    Extension(session): Extension<Arc<Session>>,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, MissionApiError> {
    let (id, operation) = mission(&state, &session, &uri)?;
    if operation != "plans/context" {
        return Err(MissionApiError::invalid());
    }
    let query: demo::ConstructionPlanContextRequest =
        codec::decode_query(&uri, &state.0.scope.mission_id)?;
    if query.max_nodes > 32
        || (!query.after_task_name.is_empty()
            && (!valid_name(&query.after_task_name) || query.expected_revision == 0))
    {
        return Err(MissionApiError::invalid());
    }
    let mut owner = state.0.owner.lock().await;
    owner.check_scope(&session.actor, &state.0.scope).await?;
    let (sequence, catalogue, accepted) = owner.read_plan(&session.actor, id).await?;
    let catalogue = catalogue.ok_or_else(MissionApiError::unavailable)?;
    let revision = accepted.as_ref().map_or(0, |plan| plan.revision);
    if query.expected_revision != 0 && query.expected_revision != revision {
        return Err(MissionApiError::code(ErrorCode::StaleRevision));
    }
    let mut nodes = accepted.map_or_else(Vec::new, |plan| plan.nodes);
    if !query.after_task_name.is_empty()
        && !nodes
            .iter()
            .any(|node| node.task_name == query.after_task_name)
    {
        return Err(MissionApiError::invalid());
    }
    nodes.retain(|node| node.task_name > query.after_task_name);
    let maximum = if query.max_nodes == 0 {
        8
    } else {
        query.max_nodes as usize
    };
    let has_more = nodes.len() > maximum;
    nodes.truncate(maximum);
    let context = demo::ConstructionPlanContext {
        schema_version: "engram.swarm-demo/construction-plan-context.v1".into(),
        scope: Some(state.0.scope.clone()),
        mission_sequence: sequence,
        catalogue_sha256: catalogue.catalogue_sha256,
        goal_sha256: catalogue.goal_sha256,
        design_sha256: catalogue.design_sha256,
        revision,
        required_count: u32::try_from(catalogue.requirement_names.len())
            .map_err(|_| MissionApiError::unavailable())?,
        task_count: u32::try_from(catalogue.tasks.len())
            .map_err(|_| MissionApiError::unavailable())?,
        next_task_name: if has_more {
            nodes
                .last()
                .map_or_else(String::new, |node| node.task_name.clone())
        } else {
            String::new()
        },
        nodes,
        has_more,
    };
    Ok(json_response(
        StatusCode::OK,
        codec::encode(&context, MAX_RESPONSE_BYTES)?,
    ))
}
