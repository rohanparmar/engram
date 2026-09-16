//! Additive signed-source HTTP boundary. Legacy robot append is unchanged.

mod aa9_source;
mod app_source;
mod human_claim;
mod identity_review;
mod image_correction;
mod image_identity;
mod image_teaching;
mod source_evidence;

pub use image_identity::{image_identity_router, IMAGE_IDENTITY_ADMISSION_CONTRACT};

pub use image_correction::{image_correction_router, IMAGE_CORRECTION_ADMISSION_CONTRACT};

pub use image_teaching::{image_teaching_router, IMAGE_TEACHING_ADMISSION_CONTRACT};

pub use aa9_source::{aa9_source_router, AA9_SOURCE_CONTRACT};
pub use app_source::{
    app_2271d48_source_router, app_source_router, personal_b830c82_source_router,
    personal_bounded_source_router, personal_source_router, APP_SOURCE_CONTRACT,
    PERSONAL_SOURCE_CONTRACT,
};

use std::sync::Arc;
use std::time::Duration;

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use engram_core::event::MAX_EVENT_ENVELOPE_BYTES;
use engram_core::homewalk_demo::IMPORT_VERSION;
use engram_core::homewalk_ingest::VERIFIED_IMPORT_VERSION;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::homewalk_source_import::{
    SourceImportContract, PERSONAL_SOURCE_IMPORT_VERSION, SOURCE_IMPORT_VERSION,
};
use engram_core::proto::{EngramErrorCode, HomewalkFailure, HomewalkFailureReason};
use prost::Message;
use tokio::sync::Mutex;

use crate::events::{EventAppendDisposition, EventAppendResult};
use crate::homewalk::admission::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError, HomewalkAdmissionStore,
    HumanTeachingAdmissionStore, NativeImportOwner, SourceRole,
};

type Store = Arc<Mutex<HomewalkAdmissionStore<'static>>>;

/// Operational local source profile; it is not an import completion receipt.
pub const SOURCE_CONTRACT: &str = "engram.homewalk-source-admission/v1";
/// Explicit nine-entry reviewed-input profile; no v1 decoder is widened.
pub const REVIEWED_SOURCE_CONTRACT: &str = "engram.homewalk-source-admission/v2";
/// Explicit one-entry assertion admission; not qualification or accepted memory.
pub const HUMAN_TEACHING_CONTRACT: &str = "engram.homewalk-human-teaching-admission/v1";

type HumanTeachingStore = Arc<Mutex<HumanTeachingAdmissionStore>>;

/// Separately configured one-entry HUMAN assertion ingress; no existing route is widened.
pub fn human_teaching_router(store: HumanTeachingStore) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/human-teaching-assertions",
            post(append_human_teaching),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append_human_teaching(
    State(store): State<HumanTeachingStore>,
    request: Request,
) -> Response {
    append_human_assertion(&store, request)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append_human_assertion(
    store: &HumanTeachingStore,
    request: Request,
) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Review)?;
    store
        .lock()
        .await
        .authorize(&secret)
        .await
        .map_err(status)?;
    let wire = source_body(request, HUMAN_TEACHING_CONTRACT).await?;
    let receipt = store
        .lock()
        .await
        .append_human_teaching_assertion(&secret, &wire)
        .await
        .map_err(status)?;
    source_response(receipt, HUMAN_TEACHING_CONTRACT)
}

/// Mount only on the explicitly configured local Hub. Issuance/revocation remain
/// trusted operator operations and are deliberately not exposed by this Router.
pub fn router(store: Store) -> Router {
    configured_router(store, None)
}

/// Mount the same routes with one explicitly installed native import owner.
/// Native v2 and source-only POST reuse the owner's current source, evidence
/// and consent checks. Receipt GET is historical metadata; source evidence GET
/// performs a fresh dual-capability read before releasing selected bytes.
/// No installation, credential issuance or rotation endpoint is exposed.
pub fn router_with_native_import(
    store: Store,
    profile: WorldMemoryProfile,
    owner: NativeImportOwner,
) -> Router {
    configured_router(
        store,
        Some(NativeHttpOwner {
            profile,
            owner,
            image_scope: None,
            image_history: false,
            image_identity: false,
        }),
    )
}

/// Explicitly installed candidate-free image teaching and Entity privacy scope.
pub fn router_with_native_image_teaching(
    store: Store,
    profile: WorldMemoryProfile,
    owner: NativeImportOwner,
    image_scope: engram_core::entity::PrivacyScope,
) -> Router {
    configured_router(
        store,
        Some(NativeHttpOwner {
            profile,
            owner,
            image_scope: Some(image_scope),
            image_history: false,
            image_identity: false,
        }),
    )
}

/// Explicit receiving/v7 history operation over the installed personal native owner.
pub fn router_with_native_image_history(
    store: Store,
    profile: WorldMemoryProfile,
    owner: NativeImportOwner,
    image_scope: engram_core::entity::PrivacyScope,
) -> Router {
    configured_router(
        store,
        Some(NativeHttpOwner {
            profile,
            owner,
            image_scope: Some(image_scope),
            image_history: true,
            image_identity: false,
        }),
    )
}

/// Explicit receiving/v10 identity-only review over the bounded personal native owner.
pub fn router_with_native_image_identity(
    store: Store,
    profile: WorldMemoryProfile,
    owner: NativeImportOwner,
    image_scope: engram_core::entity::PrivacyScope,
) -> Router {
    configured_router(
        store,
        Some(NativeHttpOwner {
            profile,
            owner,
            image_scope: Some(image_scope),
            image_history: true,
            image_identity: true,
        }),
    )
}

struct NativeHttpOwner {
    profile: WorldMemoryProfile,
    owner: NativeImportOwner,
    image_scope: Option<engram_core::entity::PrivacyScope>,
    image_history: bool,
    image_identity: bool,
}

impl NativeHttpOwner {
    fn source_route(&self) -> ImportRoute {
        match self.owner.source_import_contract() {
            SourceImportContract::Participant => ImportRoute::SourceOnly,
            SourceImportContract::Personal => ImportRoute::PersonalSource,
        }
    }
}

fn configured_router(store: Store, native: Option<NativeHttpOwner>) -> Router {
    let source_route = native
        .as_ref()
        .map_or(ImportRoute::SourceOnly, NativeHttpOwner::source_route);
    let prefix = source_route.prefix().trim_end_matches('/');
    let personal = matches!(source_route, ImportRoute::PersonalSource);
    let image_enabled = native.as_ref().is_some_and(|n| n.image_scope.is_some());
    let history_enabled = personal && native.as_ref().is_some_and(|n| n.image_history);
    let identity_enabled = personal && native.as_ref().is_some_and(|n| n.image_identity);
    let native = native.map(|owner| Arc::new(Mutex::new(owner)));
    let verified_import = match native.as_ref() {
        Some(native) => post(reconcile_native_import).layer(Extension(Arc::clone(native))),
        None => post(reconcile_verified_import),
    };
    let mut router = Router::new()
        .route("/v1/homewalk/sources", post(append_source))
        .route("/v1/homewalk/reviews", post(append_review))
        .route("/v2/homewalk/sources", post(append_reviewed_source))
        .route("/v2/homewalk/reviews", post(append_predicate_teaching))
        .route("/v1/homewalk/imports", post(reconcile_import))
        .route("/v1/homewalk/imports/{import_id}", get(get_import))
        .route("/v2/homewalk/imports", verified_import)
        .route("/v2/homewalk/imports/{import_id}", get(get_verified_import))
        .route(
            &format!("{prefix}/{{import_id}}"),
            if personal {
                get(get_personal_source_import)
            } else {
                get(get_source_import)
            },
        );
    if let Some(native) = native {
        if identity_enabled {
            router = router.route(
                "/v2/homewalk/source-imports/{import_id}/image-identities/{assertion_event_id}",
                post(image_identity::consume)
                    .get(image_identity::read)
                    .layer(Extension(Arc::clone(&native))),
            );
        }
        if history_enabled {
            router = router.route("/v1/homewalk/image-teaching-history",
                get(image_teaching::query_history).layer(Extension(Arc::clone(&native))))
                .route("/v1/homewalk/source-imports/{import_id}/image-teachings/{assertion_event_id}/corrections/{correction_event_id}",
                    post(image_correction::consume).layer(Extension(Arc::clone(&native))));
        }
        if image_enabled {
            router = router
                .route(
                    if personal {
                        "/v2/homewalk/image-teachings"
                    } else {
                        "/v1/homewalk/image-teachings"
                    },
                    get(image_teaching::query).layer(Extension(Arc::clone(&native))),
                )
                .route(
                    &format!("{prefix}/{{import_id}}/image-teachings/{{assertion_event_id}}"),
                    post(image_teaching::consume).layer(Extension(Arc::clone(&native))),
                );
        }
        router = router
            .route(
                "/v2/homewalk/imports/{import_id}/identity-reviews/{review_event_id}",
                post(identity_review::consume).layer(Extension(Arc::clone(&native))),
            )
            .route(
                "/v1/homewalk/imports/{import_id}/human-teachings/{assertion_event_id}",
                post(human_claim::append).layer(Extension(Arc::clone(&native))),
            )
            .route(
                prefix,
                (if personal {
                    post(reconcile_personal_source_import)
                } else {
                    post(reconcile_source_import)
                })
                .layer(Extension(Arc::clone(&native))),
            )
            .route(
                &format!("{prefix}/{{import_id}}/evidence/{{event_id}}/{{reference_ordinal}}"),
                get(source_evidence::metadata).layer(Extension(Arc::clone(&native))),
            )
            .route(
                &format!("{prefix}/{{import_id}}/evidence/{{event_id}}/{{reference_ordinal}}/mcap"),
                get(source_evidence::mcap).layer(Extension(native)),
            );
    }
    router
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn private_response(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
        .headers_mut()
        .entry(header::VARY)
        .or_insert(HeaderValue::from_static(
            "X-Engram-Import-Capability, X-Engram-Review-Capability",
        ));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

async fn append_source(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Import, false)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append_review(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Review, false)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append_reviewed_source(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Import, true)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append_predicate_teaching(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Review, true)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn reconcile_import(State(store): State<Store>, request: Request) -> Response {
    import_response(import(&store, request, ImportRoute::V1, None).await)
}

async fn reconcile_verified_import(State(store): State<Store>, request: Request) -> Response {
    import_response(import(&store, request, ImportRoute::V2, None).await)
}

async fn reconcile_native_import(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(import(&store, request, ImportRoute::V2, Some(&native)).await)
}

#[derive(Clone, Copy)]
enum ImportRoute {
    V1,
    V2,
    SourceOnly,
    PersonalSource,
}
impl ImportRoute {
    const fn version(self) -> &'static str {
        match self {
            Self::V1 => IMPORT_VERSION,
            Self::V2 => VERIFIED_IMPORT_VERSION,
            Self::SourceOnly => SOURCE_IMPORT_VERSION,
            Self::PersonalSource => PERSONAL_SOURCE_IMPORT_VERSION,
        }
    }
    const fn prefix(self) -> &'static str {
        match self {
            Self::V1 => "/v1/homewalk/imports/",
            Self::V2 => "/v2/homewalk/imports/",
            Self::SourceOnly => "/v1/homewalk/source-imports/",
            Self::PersonalSource => "/v2/homewalk/source-imports/",
        }
    }
}

async fn reconcile_source_import(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(import(&store, request, ImportRoute::SourceOnly, Some(&native)).await)
}

async fn reconcile_personal_source_import(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(import(&store, request, ImportRoute::PersonalSource, Some(&native)).await)
}

async fn import(
    store: &Store,
    request: Request,
    route: ImportRoute,
    native: Option<&Mutex<NativeHttpOwner>>,
) -> Result<Response, ImportFailure> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    authorize_controller(store, &secret, route).await?;
    if request.uri().query().is_some() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    import_version(request.headers(), route)?;
    let key = one_header(request.headers(), "idempotency-key")
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_owned();
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._:-".contains(&byte))
    {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    if one_header(request.headers(), "content-type") != Some("application/x-protobuf")
        || request.headers().contains_key(header::CONTENT_ENCODING)
    {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE.into());
    }
    let body = tokio::time::timeout(
        Duration::from_secs(10),
        to_bytes(request.into_body(), MAX_EVENT_ENVELOPE_BYTES),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
    let mut store = store.lock().await;
    let wire = if let Some(native) = native {
        let mut native = native.lock().await;
        let NativeHttpOwner { profile, owner, .. } = &mut *native;
        match route {
            ImportRoute::SourceOnly => {
                store
                    .reconcile_source_import(&secret, &key, &body, owner)
                    .await
            }
            ImportRoute::PersonalSource => {
                store
                    .reconcile_personal_source_import(&secret, &key, &body, owner)
                    .await
            }
            ImportRoute::V2 => {
                store
                    .reconcile_native_import(&secret, &key, &body, profile, owner)
                    .await
            }
            ImportRoute::V1 => return Err(StatusCode::SERVICE_UNAVAILABLE.into()),
        }
    } else {
        match route {
            ImportRoute::V1 => store.reconcile_import(&secret, &key, &body).await,
            ImportRoute::V2 => store.reconcile_verified_import(&secret, &key, &body).await,
            ImportRoute::SourceOnly | ImportRoute::PersonalSource => {
                return Err(StatusCode::SERVICE_UNAVAILABLE.into())
            }
        }
    }
    .map_err(ImportFailure::from)?;
    Ok(([(header::CONTENT_TYPE, "application/x-protobuf")], wire).into_response())
}

async fn get_import(State(store): State<Store>, request: Request) -> Response {
    import_response(read_import(&store, request, ImportRoute::V1).await)
}

async fn get_verified_import(State(store): State<Store>, request: Request) -> Response {
    import_response(read_import(&store, request, ImportRoute::V2).await)
}

async fn get_source_import(State(store): State<Store>, request: Request) -> Response {
    import_response(read_import(&store, request, ImportRoute::SourceOnly).await)
}

async fn get_personal_source_import(State(store): State<Store>, request: Request) -> Response {
    import_response(read_import(&store, request, ImportRoute::PersonalSource).await)
}

async fn read_import(
    store: &Store,
    request: Request,
    route: ImportRoute,
) -> Result<Response, ImportFailure> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    authorize_controller(store, &secret, route).await?;
    if request.uri().query().is_some() || request.headers().contains_key(header::CONTENT_ENCODING) {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    import_version(request.headers(), route)?;
    let prefix = route.prefix();
    let raw_id = request
        .uri()
        .path()
        .strip_prefix(prefix)
        .ok_or(StatusCode::BAD_REQUEST)?;
    let id = uuid::Uuid::parse_str(raw_id).map_err(|_| StatusCode::BAD_REQUEST)?;
    if id.to_string() != raw_id
        || id.get_version_num() != 7
        || id.get_variant() != uuid::Variant::RFC4122
    {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let body = tokio::time::timeout(Duration::from_secs(10), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let wire = match route {
        ImportRoute::V1 => store.get_import(&secret, id).await,
        ImportRoute::V2 => store.get_verified_import(&secret, id).await,
        ImportRoute::SourceOnly => store.get_source_import(&secret, id).await,
        ImportRoute::PersonalSource => store.get_personal_source_import(&secret, id).await,
    }
    .map_err(ImportFailure::from)?
    .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(header::CONTENT_TYPE, "application/x-protobuf")], wire).into_response())
}

async fn authorize_controller(
    store: &Store,
    secret: &CapabilitySecret,
    route: ImportRoute,
) -> Result<(), StatusCode> {
    let mut store = store.lock().await;
    if matches!(route, ImportRoute::SourceOnly | ImportRoute::PersonalSource) {
        return store.authorize_source_import(secret).await.map_err(status);
    }
    let source = store
        .authorize(secret, CapabilityKind::Import)
        .await
        .map_err(status)?;
    if matches!(source.role(), SourceRole::Bridge | SourceRole::Human) {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

#[derive(Clone, Copy)]
enum ImportFailure {
    Status(StatusCode),
    UnsupportedContract,
}

impl From<StatusCode> for ImportFailure {
    fn from(status: StatusCode) -> Self {
        Self::Status(status)
    }
}

impl From<HomewalkAdmissionError> for ImportFailure {
    fn from(error: HomewalkAdmissionError) -> Self {
        if error == HomewalkAdmissionError::UnsupportedContract {
            Self::UnsupportedContract
        } else {
            Self::Status(status(error))
        }
    }
}

fn import_version(headers: &HeaderMap, route: ImportRoute) -> Result<(), ImportFailure> {
    let expected = route.version();
    match one_header(headers, "x-engram-homewalk-contract") {
        Some(actual) if actual == expected => Ok(()),
        Some(_) => Err(ImportFailure::UnsupportedContract),
        None => Err(StatusCode::BAD_REQUEST.into()),
    }
}

fn import_response(result: Result<Response, ImportFailure>) -> Response {
    let mut response = result.unwrap_or_else(import_failure);
    response.headers_mut().insert(
        header::VARY,
        HeaderValue::from_static("X-Engram-Import-Capability"),
    );
    response
}

fn import_failure(error: ImportFailure) -> Response {
    let status = match error {
        ImportFailure::Status(status) => status,
        ImportFailure::UnsupportedContract => StatusCode::BAD_REQUEST,
    };
    if status == StatusCode::NOT_FOUND {
        return status.into_response();
    }
    let (code, reason, retryable) = match error {
        ImportFailure::UnsupportedContract => (
            EngramErrorCode::ProtocolVersionMismatch,
            HomewalkFailureReason::UnsupportedContract,
            false,
        ),
        ImportFailure::Status(status) => match status {
            StatusCode::FORBIDDEN => (
                EngramErrorCode::Unauthorized,
                HomewalkFailureReason::UntrustedSource,
                false,
            ),
            StatusCode::CONFLICT => (
                EngramErrorCode::HashMismatch,
                HomewalkFailureReason::DigestConflict,
                false,
            ),
            StatusCode::SERVICE_UNAVAILABLE | StatusCode::REQUEST_TIMEOUT => (
                EngramErrorCode::Retryable,
                HomewalkFailureReason::RuntimeUnavailable,
                true,
            ),
            _ => (
                EngramErrorCode::InvalidArgument,
                HomewalkFailureReason::InvalidArgument,
                false,
            ),
        },
    };
    let failure = HomewalkFailure {
        code: code as i32,
        reason: reason as i32,
        retryable,
    };
    (
        status,
        [(header::CONTENT_TYPE, "application/x-protobuf")],
        failure.encode_to_vec(),
    )
        .into_response()
}

async fn append(
    store: &Store,
    request: Request,
    kind: CapabilityKind,
    reviewed: bool,
) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), kind)?;
    // No body extractor: even polling an untrusted request body happens only
    // after current durable authorization. Writes recheck after body receipt.
    store
        .lock()
        .await
        .authorize(&secret, kind)
        .await
        .map_err(status)?;
    let expected = if reviewed {
        REVIEWED_SOURCE_CONTRACT
    } else {
        SOURCE_CONTRACT
    };
    let body = source_body(request, expected).await?;
    let mut store = store.lock().await;
    let receipt = if reviewed {
        store.append_reviewed_source(&secret, kind, &body).await
    } else {
        store.append_source(&secret, kind, &body).await
    }
    .map_err(status)?;
    source_response(receipt, expected)
}

async fn source_body(request: Request, expected: &str) -> Result<axum::body::Bytes, StatusCode> {
    if request.uri().query().is_some()
        || one_header(request.headers(), "x-engram-homewalk-contract") != Some(expected)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if one_header(request.headers(), "content-type") != Some("application/x-protobuf")
        || request.headers().contains_key(header::CONTENT_ENCODING)
    {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    tokio::time::timeout(
        Duration::from_secs(10),
        to_bytes(request.into_body(), MAX_EVENT_ENVELOPE_BYTES),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)
}

fn source_response(receipt: EventAppendResult, expected: &str) -> Result<Response, StatusCode> {
    let disposition = match receipt.disposition {
        EventAppendDisposition::Accepted(_) => "ACCEPTED",
        EventAppendDisposition::Duplicate(_) => "DUPLICATE",
        _ => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };
    Ok(Json(serde_json::json!({
        "contractVersion": expected,
        "eventId": receipt.event_id.ok_or(StatusCode::INTERNAL_SERVER_ERROR)?.to_string(),
        "disposition": disposition,
        "admissionScope": receipt.admission_scope.as_str()
    }))
    .into_response())
}

fn header_secret(
    headers: &HeaderMap,
    kind: CapabilityKind,
) -> Result<CapabilitySecret, StatusCode> {
    let header = one_header(headers, kind.header_name()).ok_or(StatusCode::FORBIDDEN)?;
    CapabilitySecret::from_header(header).map_err(|_| StatusCode::FORBIDDEN)
}

fn one_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

const fn status(error: HomewalkAdmissionError) -> StatusCode {
    match error {
        HomewalkAdmissionError::AccessDenied | HomewalkAdmissionError::InvalidCapability => {
            StatusCode::FORBIDDEN
        }
        HomewalkAdmissionError::InvalidEnvelope | HomewalkAdmissionError::UnsupportedContract => {
            StatusCode::BAD_REQUEST
        }
        HomewalkAdmissionError::Conflict => StatusCode::CONFLICT,
        HomewalkAdmissionError::Database
        | HomewalkAdmissionError::InvalidConfiguration
        | HomewalkAdmissionError::EntropyUnavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}
