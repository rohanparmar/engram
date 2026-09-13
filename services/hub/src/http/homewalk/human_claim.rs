//! Transport for the existing canonical native HUMAN teaching owner.
use super::{
    authorize_controller, header, header_secret, import_response, one_header, to_bytes, Arc,
    CapabilityKind, Duration, Extension, ImportFailure, ImportRoute, IntoResponse, Json, Mutex,
    NativeHttpOwner, Request, Response, State, StatusCode, Store,
};
use uuid::Uuid;

const CONTRACT: &str = "engram.native-human-normal-location-claim/v1";

pub(super) async fn append(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(consume(&store, &native, request).await)
}

async fn consume(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
) -> Result<Response, ImportFailure> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    authorize_controller(store, &secret, ImportRoute::V2).await?;
    if request.uri().query().is_some() || request.headers().contains_key(header::CONTENT_ENCODING) {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    match one_header(request.headers(), "x-engram-homewalk-contract") {
        Some(CONTRACT) => (),
        Some(_) => return Err(ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let (import, assertion) = request
        .uri()
        .path()
        .strip_prefix("/v1/homewalk/imports/")
        .and_then(|path| path.split_once("/human-teachings/"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let (import, assertion) = (uuid(import)?, uuid(assertion)?);
    let body = tokio::time::timeout(Duration::from_secs(10), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let NativeHttpOwner { profile, owner, .. } = &mut *native;
    let receipt = store
        .append_native_human_teaching_claim(&secret, import, assertion, profile, owner)
        .await
        .map_err(ImportFailure::from)?;
    let claim = receipt.claim();
    Ok(Json(serde_json::json!({
        "contract_version": CONTRACT,
        "import_id": import.to_string(),
        "assertion_event_id": assertion.to_string(),
        "claim_id": Uuid::from_bytes(claim.claim_id().into_bytes()).to_string(),
        "claim_status": claim.status().as_str(),
        "proposer_type": claim.provenance().proposer().proposer_type().as_str(),
    }))
    .into_response())
}

pub(super) fn uuid(text: &str) -> Result<Uuid, StatusCode> {
    Uuid::parse_str(text)
        .ok()
        .filter(|id| {
            id.to_string() == text
                && id.get_version_num() == 7
                && id.get_variant() == uuid::Variant::RFC4122
        })
        .ok_or(StatusCode::BAD_REQUEST)
}
