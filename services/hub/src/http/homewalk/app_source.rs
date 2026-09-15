//! Explicit unsigned-app assertion transport; previous ingress remains unchanged.
use super::{
    header_secret, post, private_response, source_body, source_response, status, Arc,
    CapabilityKind, IntoResponse, Mutex, Request, Response, Router, State, StatusCode,
};
use crate::homewalk::admission::AppSourceAdmissionStore;
use crate::homewalk::native_profile::NativeProfile;

type AppStore = Arc<Mutex<AppSourceAdmissionStore>>;

/// One-entry BRIDGE assertion transport, not imported-material verification.
pub const APP_SOURCE_CONTRACT: &str = "engram.homewalk-app-source-admission/v1";
/// Separately installed personal assertion admission; never a consent grant.
pub const PERSONAL_SOURCE_CONTRACT: &str = "engram.homewalk-personal-source-admission/v1";

/// Mount only with the explicitly constructed personal assertion owner.
pub fn personal_source_router(store: AppStore) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/source-verifications/personal-3def75f",
            post(append_personal),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append_personal(State(store): State<AppStore>, request: Request) -> Response {
    checked_personal_append(&store, request, NativeProfile::Personal3def75f)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

/// Mount only with the explicitly constructed b830c82 personal assertion owner.
pub fn personal_b830c82_source_router(store: AppStore) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/source-verifications/personal-b830c82",
            post(append_personal_b830c82),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append_personal_b830c82(State(store): State<AppStore>, request: Request) -> Response {
    checked_personal_append(&store, request, NativeProfile::PersonalB830c82)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

/// Mount only with the explicitly constructed bounded 22ba9d8 personal owner.
pub fn personal_bounded_source_router(store: AppStore) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/source-verifications/personal-bounded-22ba9d8",
            post(append_personal_bounded),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append_personal_bounded(State(store): State<AppStore>, request: Request) -> Response {
    checked_personal_append(&store, request, NativeProfile::PersonalBounded22ba9d8)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn checked_personal_append(
    store: &AppStore,
    request: Request,
    profile: NativeProfile,
) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    store
        .lock()
        .await
        .authorize_personal(&secret, profile)
        .await
        .map_err(status)?;
    let wire = source_body(request, PERSONAL_SOURCE_CONTRACT).await?;
    let receipt = store
        .lock()
        .await
        .append_source_verification(&secret, &wire)
        .await
        .map_err(status)?;
    source_response(receipt, PERSONAL_SOURCE_CONTRACT)
}

/// Mount only with the explicitly constructed app source owner.
pub fn app_source_router(store: AppStore) -> Router {
    Router::new()
        .route("/v1/homewalk/source-verifications/8f16d1b", post(append))
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append(State(store): State<AppStore>, request: Request) -> Response {
    checked_append(&store, request, false)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

/// Mount only the explicitly constructed 2271d48 app source owner.
pub fn app_2271d48_source_router(store: AppStore) -> Router {
    Router::new()
        .route(
            "/v1/homewalk/source-verifications/2271d48",
            post(append_2271d48),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append_2271d48(State(store): State<AppStore>, request: Request) -> Response {
    checked_append(&store, request, true)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn checked_append(
    store: &AppStore,
    request: Request,
    current_2271d48: bool,
) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    store
        .lock()
        .await
        .authorize(&secret, current_2271d48)
        .await
        .map_err(status)?;
    let wire = source_body(request, APP_SOURCE_CONTRACT).await?;
    let receipt = store
        .lock()
        .await
        .append_source_verification(&secret, &wire)
        .await
        .map_err(status)?;
    source_response(receipt, APP_SOURCE_CONTRACT)
}
