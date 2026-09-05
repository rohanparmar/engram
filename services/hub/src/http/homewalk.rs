//! Additive signed-source HTTP boundary. Legacy robot append is unchanged.

use std::sync::Arc;
use std::time::Duration;

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use engram_core::event::MAX_EVENT_ENVELOPE_BYTES;
use tokio::sync::Mutex;

use crate::events::EventAppendDisposition;
use crate::homewalk::admission::{
    CapabilityKind, CapabilitySecret, HomewalkAdmissionError, HomewalkAdmissionStore,
};

type Store = Arc<Mutex<HomewalkAdmissionStore<'static>>>;

/// Operational local source profile; it is not an import completion receipt.
pub const SOURCE_CONTRACT: &str = "engram.homewalk-source-admission/v1";

/// Mount only on the explicitly configured local Hub. Issuance/revocation remain
/// trusted operator operations and are deliberately not exposed by this Router.
pub fn router(store: Store) -> Router {
    Router::new()
        .route("/v1/homewalk/sources", post(append_source))
        .route("/v1/homewalk/reviews", post(append_review))
        .with_state(store)
        .layer(axum::middleware::map_response(private_response))
}

async fn private_response(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::VARY,
        HeaderValue::from_static("X-Engram-Import-Capability, X-Engram-Review-Capability"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

async fn append_source(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Import)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append_review(State(store): State<Store>, request: Request) -> Response {
    append(&store, request, CapabilityKind::Review)
        .await
        .unwrap_or_else(IntoResponse::into_response)
}

async fn append(
    store: &Store,
    request: Request,
    kind: CapabilityKind,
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
    if request.uri().query().is_some()
        || one_header(request.headers(), "x-engram-homewalk-contract") != Some(SOURCE_CONTRACT)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if one_header(request.headers(), "content-type") != Some("application/x-protobuf")
        || request.headers().contains_key(header::CONTENT_ENCODING)
    {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let body = tokio::time::timeout(
        Duration::from_secs(10),
        to_bytes(request.into_body(), MAX_EVENT_ENVELOPE_BYTES),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
    let receipt = store
        .lock()
        .await
        .append_source(&secret, kind, &body)
        .await
        .map_err(status)?;
    let disposition = match receipt.disposition {
        EventAppendDisposition::Accepted(_) => "ACCEPTED",
        EventAppendDisposition::Duplicate(_) => "DUPLICATE",
        _ => return Err(StatusCode::INTERNAL_SERVER_ERROR),
    };
    Ok(Json(serde_json::json!({
        "contractVersion": SOURCE_CONTRACT,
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
        HomewalkAdmissionError::InvalidEnvelope => StatusCode::BAD_REQUEST,
        HomewalkAdmissionError::Conflict => StatusCode::CONFLICT,
        HomewalkAdmissionError::Database
        | HomewalkAdmissionError::InvalidConfiguration
        | HomewalkAdmissionError::EntropyUnavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}
