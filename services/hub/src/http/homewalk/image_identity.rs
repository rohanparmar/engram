//! Explicit identity-only HUMAN operations; no spatial claim effects.
use super::{
    authorize_controller, header, header_secret, import_response, one_header, to_bytes, Arc,
    CapabilityKind, Duration, Extension, ImportFailure, ImportRoute, IntoResponse, Json, Mutex,
    NativeHttpOwner, Request, Response, State, StatusCode, Store,
};
use crate::homewalk::admission::{ImageIdentityMemory, NativeEvidenceReadError};
use engram_core::homewalk_image_identity::VERSION;

/// Separate signed HUMAN assertion ingress, selected only by receiving/v10.
pub const IMAGE_IDENTITY_ADMISSION_CONTRACT: &str =
    "engram.homewalk-human-image-identity-admission/v1";
type ImageStore = Arc<Mutex<crate::homewalk::admission::ImageIdentityAdmissionStore>>;
const DEADLINE: Duration = Duration::from_secs(30);

pub fn image_identity_router(store: ImageStore) -> axum::Router {
    axum::Router::new()
        .route(
            "/v1/homewalk/human-image-identity-assertions",
            axum::routing::post(admit),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(super::private_response))
}
async fn admit(State(store): State<ImageStore>, request: Request) -> Response {
    tokio::time::timeout(DEADLINE, admission(&store, request))
        .await
        .unwrap_or(Err(StatusCode::SERVICE_UNAVAILABLE))
        .unwrap_or_else(IntoResponse::into_response)
}
async fn admission(store: &ImageStore, request: Request) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Review)?;
    store
        .lock()
        .await
        .authorize(&secret)
        .await
        .map_err(super::status)?;
    let wire = super::source_body(request, IMAGE_IDENTITY_ADMISSION_CONTRACT).await?;
    let result = store
        .lock()
        .await
        .append_image_identity(&secret, &wire)
        .await
        .map_err(super::status)?;
    super::source_response(result, IMAGE_IDENTITY_ADMISSION_CONTRACT)
}

pub(super) async fn consume(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    response(&store, &native, request, true).await
}
pub(super) async fn read(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    response(&store, &native, request, false).await
}
async fn response(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
    write: bool,
) -> Response {
    let mut result = import_response(
        tokio::time::timeout(DEADLINE, identity(store, native, request, write))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    );
    result.headers_mut().insert(
        header::VARY,
        super::HeaderValue::from_static(if write {
            "X-Engram-Import-Capability"
        } else {
            "X-Engram-Memory-Capability"
        }),
    );
    result
}
async fn identity(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
    write: bool,
) -> Result<Response, ImportFailure> {
    let kind = if write {
        CapabilityKind::Import
    } else {
        CapabilityKind::MemoryRead
    };
    let secret = header_secret(request.headers(), kind)?;
    if write {
        authorize_controller(store, &secret, ImportRoute::PersonalSource).await?;
    } else {
        store
            .lock()
            .await
            .authorize(&secret, kind)
            .await
            .map_err(ImportFailure::from)?;
    }
    if request.uri().query().is_some() || request.headers().contains_key(header::CONTENT_ENCODING) {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    match one_header(request.headers(), "x-engram-homewalk-contract") {
        Some(VERSION) => (),
        Some(_) => return Err(ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let (import, assertion) = request
        .uri()
        .path()
        .strip_prefix(ImportRoute::PersonalSource.prefix())
        .and_then(|path| path.split_once("/image-identities/"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let (import, assertion) = (
        super::human_claim::uuid(import)?,
        super::human_claim::uuid(assertion)?,
    );
    let body = tokio::time::timeout(Duration::from_secs(2), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let native = &mut *native;
    let privacy = native
        .image_scope
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    if write {
        let stored = store
            .consume_image_identity(&secret, import, assertion, privacy, &mut native.owner)
            .await
            .map_err(failure)?;
        // Type is verified through the canonical Entity owner; do not infer it from a name.
        let kind = entity_kind(stored.assertion.entity_type)?;
        let effects = stored.effects;
        Ok(Json(serde_json::json!({"contract_version":VERSION,"phase":"IDENTITY_STORED","entity_type":kind,"effects":effects})).into_response())
    } else {
        let result = store
            .read_image_identity(&secret, import, assertion, privacy, &mut native.owner)
            .await
            .map_err(failure)?;
        memory_response(result)
    }
}
fn failure(error: NativeEvidenceReadError) -> ImportFailure {
    match error {
        NativeEvidenceReadError::Admission(error) => error.into(),
        NativeEvidenceReadError::ResourceLimit => StatusCode::PAYLOAD_TOO_LARGE.into(),
    }
}
fn memory_response(read: ImageIdentityMemory) -> Result<Response, ImportFailure> {
    use super::image_teaching::{hex, image_response, stamp};
    use engram_core::proto::homewalk_image_entity_intent::Decision;
    let assertion = read.assertion;
    let scope = assertion
        .scope
        .as_ref()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let intent = assertion
        .identity
        .as_ref()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let (decision, name) = match intent
        .decision
        .as_ref()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?
    {
        Decision::CreateDistinct(named) => ("CREATE_DISTINCT", Some(named.name.as_str())),
        Decision::SelectExistingEntityId(_) => ("SELECT_EXISTING", None),
    };
    let point = intent
        .image_point
        .as_ref()
        .map(|v| serde_json::json!({"x":v.x,"y":v.y}));
    let kind = entity_kind(assertion.entity_type)?;
    Ok(Json(serde_json::json!({"contract_version":VERSION,"checked_at":stamp(read.checked_at),
        "scope":{"tenant_id":uuid::Uuid::from_slice(&scope.tenant_id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,
            "site_id":uuid::Uuid::from_slice(&scope.site_id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,
            "purpose":scope.purpose,"privacy_class":engram_core::proto::PrivacyClass::try_from(scope.privacy_class).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?.as_str_name()},
        "effects":read.effects,"entity_type":kind,"decision":decision,"name":name,"image_point":point,
        "reviewer_type":"HUMAN","reviewed_by_actor_id":read.reviewed_by_actor_id,"recorded_at":stamp(read.recorded_at),
        "independently_observed":false,"relationship_asserted":false,
        "source_import_request_sha256":hex(&assertion.source_import_request_sha256),
        "image":image_response(assertion.image.as_ref().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?, &read.original_image,
            ImportRoute::PersonalSource, read.effects.source_import_id)?})).into_response())
}

fn entity_kind(kind: i32) -> Result<&'static str, StatusCode> {
    match kind {
        3 => Ok("OBJECT_INSTANCE"),
        4 => Ok("PLACE"),
        _ => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}
