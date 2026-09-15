//! Import-scoped current source identity explanations, never canonical observations.
use super::{
    one_capability, parse_exact_uuid_path, to_bytes, world, ExactTime, HeaderMap,
    InspectorHttpError, InspectorHttpState, InspectorReadError, IntoResponse, OriginalUri,
    Response, Serialize, State, Uri, Uuid,
};
use engram_hub::homewalk::admission::{CurrentNativeIdentity, IdentityCheckState};

#[derive(Serialize)]
struct IdentityCheck {
    candidate_id: String,
    external_identity_id: String,
    status: &'static str,
    observed_entity_id: Option<Uuid>,
    resolved_entity_id: Option<Uuid>,
    hypothesis_id: Option<Uuid>,
    review_hypothesis_id: Option<Uuid>,
}
#[derive(Serialize)]
struct IdentityReport {
    contract_version: &'static str,
    import_id: Uuid,
    checked_at: ExactTime,
    canonical_observations_available: bool,
    identity_checks: Vec<IdentityCheck>,
}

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
    let path = uri
        .path()
        .strip_suffix("/identity")
        .ok_or_else(InspectorHttpError::invalid)?;
    let import = parse_exact_uuid_path(path, "/v1/homewalk/imports/")?;
    let data = state
        .data
        .as_ref()
        .ok_or_else(InspectorHttpError::not_configured)?;
    let reports = data.read_native_identity(import).await.map_err(map_error)?;
    if reports.len() != 1 || reports[0].import_id() != import {
        return Err(InspectorHttpError::from_read(
            InspectorReadError::InvalidStoredState,
        ));
    }
    let report = &reports[0];
    if report.identities().len() > 256 {
        return Err(InspectorHttpError::from_read(
            InspectorReadError::ResourceLimit,
        ));
    }
    let identity_checks = report
        .identities()
        .iter()
        .map(|check| IdentityCheck {
            candidate_id: check.candidate_id().to_owned(),
            external_identity_id: check.external_identity_id().to_owned(),
            status: match check.state() {
                IdentityCheckState::Current => "CURRENT",
                IdentityCheckState::Unavailable => "UNAVAILABLE",
                IdentityCheckState::NoLongerCurrent => "NO_LONGER_CURRENT",
                IdentityCheckState::Rejected => "REJECTED",
                IdentityCheckState::Unresolved => "UNRESOLVED",
            },
            observed_entity_id: check
                .current()
                .map(CurrentNativeIdentity::observed_entity_id),
            resolved_entity_id: check
                .current()
                .map(CurrentNativeIdentity::resolved_entity_id),
            hypothesis_id: check.current().map(CurrentNativeIdentity::hypothesis_id),
            review_hypothesis_id: check.review_hypothesis_id(),
        })
        .collect();
    let checked = report.identity_checked_at();
    let body = serde_json::to_vec(&IdentityReport {
        contract_version: "engram.native-identity-explanation/draft-v1",
        import_id: import,
        checked_at: ExactTime::from_parts(
            checked.seconds(),
            i32::try_from(checked.nanos()).map_err(|_| {
                InspectorHttpError::from_read(InspectorReadError::InvalidStoredState)
            })?,
        )
        .map_err(InspectorHttpError::from_read)?,
        canonical_observations_available: false,
        identity_checks,
    })
    .map_err(|_| InspectorHttpError::from_read(InspectorReadError::InvalidStoredState))?;
    if body.len() > 1_048_576 {
        return Err(InspectorHttpError::from_read(
            InspectorReadError::ResourceLimit,
        ));
    }
    Ok(([("content-type", "application/json")], body).into_response())
}
pub(super) fn map_error(error: world::InspectorWorldError) -> InspectorHttpError {
    use world::InspectorWorldError as E;
    match error {
        E::OwnerUnavailable => InspectorHttpError::not_configured(),
        E::AccessDenied => InspectorHttpError::access_denied(),
        E::InvalidRequest => InspectorHttpError::invalid(),
        E::ResourceLimit => InspectorHttpError::from_read(InspectorReadError::ResourceLimit),
        E::InvalidStoredState => {
            InspectorHttpError::from_read(InspectorReadError::InvalidStoredState)
        }
        E::Database => InspectorHttpError::from_read(InspectorReadError::Database),
    }
}
