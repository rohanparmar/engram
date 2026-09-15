//! Transport for a separately admitted HUMAN review over an immutable native import.
use super::{
    authorize_controller, header, header_secret, human_claim, import_response, one_header,
    to_bytes, Arc, CapabilityKind, Duration, Extension, ImportFailure, ImportRoute, IntoResponse,
    Message, Mutex, NativeHttpOwner, Request, Response, State, StatusCode, Store,
};
use engram_core::homewalk_demo::IDENTITY_VERSION;

pub(super) async fn consume(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(
        tokio::time::timeout(Duration::from_secs(30), append(&store, &native, request))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    )
}

async fn append(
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
        Some(IDENTITY_VERSION) => (),
        Some(_) => return Err(ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let (import, review) = request
        .uri()
        .path()
        .strip_prefix("/v2/homewalk/imports/")
        .and_then(|path| path.split_once("/identity-reviews/"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let (import, review) = (human_claim::uuid(import)?, human_claim::uuid(review)?);
    let body = tokio::time::timeout(Duration::from_secs(2), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let NativeHttpOwner { profile, owner, .. } = &mut *native;
    let mapping = store
        .consume_native_identity_review(&secret, import, review, profile, owner)
        .await
        .map_err(ImportFailure::from)?;
    let mut response = (
        [(header::CONTENT_TYPE, "application/x-protobuf")],
        mapping.encode_to_vec(),
    )
        .into_response();
    response.headers_mut().insert(
        "x-engram-homewalk-contract",
        super::HeaderValue::from_static(IDENTITY_VERSION),
    );
    Ok(response)
}
