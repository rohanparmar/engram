//! The actual retained HUMAN teaching, distinct from independently observed truth.
use super::{
    native_identity::map_error, one_capability, parse_exact_uuid_path, to_bytes, ExactTime,
    HeaderMap, InspectorHttpError, InspectorHttpState, InspectorReadError, IntoResponse,
    OriginalUri, Response, State, Uri, Uuid,
};
use engram_core::claim::{ExactTimestamp, ScalarValue};

pub(super) async fn get(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Response {
    let mut response = read(state, headers, uri, request).await.into_response();
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        "vary",
        axum::http::HeaderValue::from_static("X-Engram-Memory-Capability"),
    );
    response
}

async fn read(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: Uri,
    request: axum::extract::Request,
) -> Result<Response, InspectorHttpError> {
    let capability = one_capability(&headers)?;
    if !state.authorize(capability) {
        return Err(InspectorHttpError::access_denied());
    }
    if uri.query().is_some() || headers.contains_key("content-encoding") {
        return Err(InspectorHttpError::invalid());
    }
    if !tokio::time::timeout(
        std::time::Duration::from_secs(2),
        to_bytes(request.into_body(), 1),
    )
    .await
    .map_err(|_| InspectorHttpError::invalid())?
    .map_err(|_| InspectorHttpError::invalid())?
    .is_empty()
    {
        return Err(InspectorHttpError::invalid());
    }
    let (import, assertion) = uri
        .path()
        .split_once("/human-teachings/")
        .ok_or_else(InspectorHttpError::invalid)?;
    let import = parse_exact_uuid_path(import, "/v1/homewalk/imports/")?;
    let assertion = parse_exact_uuid_path(assertion, "")?;
    let data = state
        .data
        .as_ref()
        .ok_or_else(InspectorHttpError::not_configured)?;
    let teaching = data
        .read_native_teaching(import, assertion)
        .await
        .map_err(map_error)?;
    let claim = teaching.claim();
    let ScalarValue::Entity(place) = claim.proposition().value() else {
        return Err(invalid_stored());
    };
    let selected = teaching
        .source_evidence()
        .iter()
        .map(|selection| {
            let event = Uuid::from_slice(&selection.event_id).map_err(|_| invalid_stored())?;
            let ordinal = selection.evidence_ref_ordinal.ok_or_else(invalid_stored)?;
            Ok(
                serde_json::json!({ "event_id": event, "reference_ordinal": ordinal,
            "evidence_path": format!("/v1/homewalk/imports/{import}/evidence/{event}/{ordinal}") }),
            )
        })
        .collect::<Result<Vec<_>, InspectorHttpError>>()?;
    let body = serde_json::to_vec(&serde_json::json!({
        "contract_version": "engram.native-human-teaching-read/draft-v1",
        "import_id": import,
        "assertion_event_id": assertion,
        "claim_id": Uuid::from_bytes(claim.claim_id().into_bytes()),
        "subject_entity_id": Uuid::from_bytes(claim.proposition().subject().into_bytes()),
        "predicate": claim.proposition().predicate().as_str(),
        "place_entity_id": Uuid::from_bytes(place.into_bytes()),
        "claim_status": claim.status().as_str(),
        "proposer_type": claim.provenance().proposer().proposer_type().as_str(),
        "source_event_id": Uuid::from_bytes(claim.provenance().source_event_id().into_bytes()),
        "proposed_by_actor_id": Uuid::from_bytes(claim.provenance().proposed_by_actor_id().into_bytes()),
        "valid_from": stamp(claim.valid_time().start())?,
        "valid_until": claim.valid_time().end().map(stamp).transpose()?,
        "recorded_at": stamp(claim.recorded_at().timestamp())?,
        "initial_confidence": claim.initial_confidence().get(),
        "initial_confidence_ieee754_hex": format!("{:016x}", claim.initial_confidence().get().to_bits()),
        "independently_observed": false,
        "source_evidence": selected,
    })).map_err(|_| invalid_stored())?;
    if body.len() > 1_048_576 {
        return Err(InspectorHttpError::from_read(
            InspectorReadError::ResourceLimit,
        ));
    }
    Ok(([("content-type", "application/json")], body).into_response())
}

fn stamp(value: ExactTimestamp) -> Result<ExactTime, InspectorHttpError> {
    ExactTime::from_parts(
        value.seconds(),
        i32::try_from(value.nanos()).map_err(|_| invalid_stored())?,
    )
    .map_err(InspectorHttpError::from_read)
}
fn invalid_stored() -> InspectorHttpError {
    InspectorHttpError::from_read(InspectorReadError::InvalidStoredState)
}
