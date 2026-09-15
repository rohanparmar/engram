//! Explicit aa9 source profile. Existing v1/v2 ingress keeps its own registry.
use super::{
    header_secret, post, private_response, source_body, source_response, status, Arc,
    CapabilityKind, IntoResponse, Mutex, Request, Response, Router, State, StatusCode,
};
use crate::homewalk::admission::Aa9SourceAdmissionStore;

type Aa9Store = Arc<Mutex<Aa9SourceAdmissionStore>>;

/// The one-entry BRIDGE assertion transport; it does not verify imported material.
pub const AA9_SOURCE_CONTRACT: &str = "engram.homewalk-aa9-source-admission/v1";

/// Mount only with the explicitly constructed local aa9 source owner.
pub fn aa9_source_router(store: Aa9Store) -> Router {
    Router::new()
        .route("/v1/homewalk/source-verifications/aa9aad6", post(append))
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn append(State(store): State<Aa9Store>, request: Request) -> Response {
    checked_append(&store, request)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn checked_append(store: &Aa9Store, request: Request) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    store
        .lock()
        .await
        .authorize(&secret)
        .await
        .map_err(status)?;
    let wire = source_body(request, AA9_SOURCE_CONTRACT).await?;
    let receipt = store
        .lock()
        .await
        .append_source_verification(&secret, &wire)
        .await
        .map_err(status)?;
    source_response(receipt, AA9_SOURCE_CONTRACT)
}
