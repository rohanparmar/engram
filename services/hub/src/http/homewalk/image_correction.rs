//! Explicit configured HUMAN correction admission and canonical consumption.
use super::{
    header_secret, Arc, CapabilityKind, Duration, IntoResponse, Mutex, Request, Response, State,
    StatusCode,
};

pub const IMAGE_CORRECTION_ADMISSION_CONTRACT: &str =
    "engram.homewalk-human-image-correction-admission/v1";
type CorrectionStore = Arc<Mutex<crate::homewalk::admission::ImageCorrectionAdmissionStore>>;

pub fn image_correction_router(store: CorrectionStore) -> axum::Router {
    axum::Router::new()
        .route(
            "/v1/homewalk/human-image-correction-assertions",
            axum::routing::post(admit),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(super::private_response))
}

async fn admit(State(store): State<CorrectionStore>, request: Request) -> Response {
    tokio::time::timeout(Duration::from_secs(30), admission(&store, request))
        .await
        .unwrap_or(Err(StatusCode::SERVICE_UNAVAILABLE))
        .unwrap_or_else(IntoResponse::into_response)
}
async fn admission(store: &CorrectionStore, request: Request) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Review)?;
    store
        .lock()
        .await
        .authorize(&secret)
        .await
        .map_err(super::status)?;
    let wire = super::source_body(request, IMAGE_CORRECTION_ADMISSION_CONTRACT).await?;
    let result = store
        .lock()
        .await
        .append_image_correction(&secret, &wire)
        .await
        .map_err(super::status)?;
    super::source_response(result, IMAGE_CORRECTION_ADMISSION_CONTRACT)
}

pub(super) async fn consume(
    State(store): State<super::Store>,
    super::Extension(native): super::Extension<Arc<Mutex<super::NativeHttpOwner>>>,
    request: Request,
) -> Response {
    super::import_response(
        tokio::time::timeout(Duration::from_secs(30), append(&store, &native, request))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    )
}

async fn append(
    store: &super::Store,
    native: &Mutex<super::NativeHttpOwner>,
    request: Request,
) -> Result<Response, super::ImportFailure> {
    use crate::homewalk::admission::ImageCorrectionSelection;
    use engram_core::homewalk_image_correction::VERSION;
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    super::authorize_controller(store, &secret, super::ImportRoute::SourceOnly).await?;
    if request.uri().query().is_some()
        || request
            .headers()
            .contains_key(super::header::CONTENT_ENCODING)
    {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    match super::one_header(request.headers(), "x-engram-homewalk-contract") {
        Some(VERSION) => (),
        Some(_) => return Err(super::ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let (import, rest) = request
        .uri()
        .path()
        .strip_prefix("/v1/homewalk/source-imports/")
        .and_then(|path| path.split_once("/image-teachings/"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let (assertion, correction) = rest
        .split_once("/corrections/")
        .ok_or(StatusCode::BAD_REQUEST)?;
    let selection = ImageCorrectionSelection {
        source_import_id: super::human_claim::uuid(import)?,
        assertion_event_id: super::human_claim::uuid(assertion)?,
        correction_event_id: super::human_claim::uuid(correction)?,
    };
    let body = tokio::time::timeout(
        Duration::from_secs(2),
        super::to_bytes(request.into_body(), 1),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let native = &mut *native;
    let result = store
        .consume_image_correction(
            &secret,
            &selection,
            native
                .image_scope
                .as_ref()
                .ok_or(StatusCode::SERVICE_UNAVAILABLE)?,
            &mut native.owner,
        )
        .await
        .map_err(super::ImportFailure::from)?;
    Ok(super::Json(
        serde_json::json!({"contract_version":VERSION,"phase":"CORRECTION_STORED",
        "claim_status":"PROPOSED","proposer_type":"HUMAN","effects":result}),
    )
    .into_response())
}
