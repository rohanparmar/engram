//! HTTP/JSON adapter for exact-wire Event append.

use std::sync::Arc;
use std::time::SystemTime;

use axum::extract::rejection::JsonRejection;
use axum::extract::DefaultBodyLimit;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chrono::{DateTime, SecondsFormat, Utc};
use engram_core::proto::{ArtifactVersion, Compression, RequestContext};
use serde::{Deserialize, Serialize};

use crate::append::{
    draft_batch_hash, AppendCall, AppendError, AppendEventResult, AppendEvents, AppendReason,
    AppendReply, AppendStatus, EventBatchSink, TrustedEventScope,
};

const IDEMPOTENCY_HEADER: &str = "idempotency-key";
const IDEMPOTENCY_PREFIX: &str = "sha256:";
const MAX_HTTP_JSON_BYTES: usize = 6 * 1024 * 1024;

struct HttpState<B> {
    append: Arc<AppendEvents<B>>,
    scope: TrustedEventScope,
}

impl<B> Clone for HttpState<B> {
    fn clone(&self) -> Self {
        Self {
            append: Arc::clone(&self.append),
            scope: self.scope.clone(),
        }
    }
}

/// Builds the M1-006 HTTP candidate router.
pub fn router<B>(append: Arc<AppendEvents<B>>, scope: TrustedEventScope) -> Router
where
    B: EventBatchSink + 'static,
{
    Router::new()
        .route("/v1/events:append", post(append_events::<B>))
        .with_state(HttpState { append, scope })
        .layer(DefaultBodyLimit::max(MAX_HTTP_JSON_BYTES))
}

async fn append_events<B>(
    State(state): State<HttpState<B>>,
    headers: HeaderMap,
    body: Result<Json<HttpAppendRequest>, JsonRejection>,
) -> Result<Json<HttpAppendResponse>, HttpError>
where
    B: EventBatchSink + 'static,
{
    let Json(body) = body.map_err(|error| HttpError::from_json_rejection(&error))?;
    let event_wires = body
        .event_wires
        .iter()
        .map(|wire| decode(wire, "eventWires must contain padded base64"))
        .collect::<Result<Vec<_>, _>>()?;
    let batch_hash = decode(&body.batch_hash, "batchHash must be padded base64")?;
    if batch_hash.len() != 32 {
        return Err(HttpError::bad_request("batchHash must contain 32 bytes"));
    }
    let idempotency_key = headers
        .get(IDEMPOTENCY_HEADER)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| HttpError::bad_request("Idempotency-Key is required"))?;
    let expected_key = format!("{IDEMPOTENCY_PREFIX}{}", body.batch_hash);
    if idempotency_key != expected_key {
        return Err(HttpError::conflict(
            "Idempotency-Key does not bind to the exact request batch",
        ));
    }
    if draft_batch_hash(&event_wires).as_slice() != batch_hash {
        return Err(HttpError::from_append(AppendError::BatchHashMismatch));
    }
    let compression = match body.compression.as_str() {
        "COMPRESSION_NONE" => Compression::None as i32,
        _ => return Err(HttpError::from_append(AppendError::UnsupportedCompression)),
    };
    let reply = state
        .append
        .append(
            &state.scope,
            AppendCall {
                request_context: Some(body.context.try_into_proto()?),
                robot_boot_id: decode(&body.robot_boot_id, "robotBootId must be padded base64")?,
                event_wires,
                compression,
                batch_hash,
            },
        )
        .await
        .map_err(HttpError::from_append)?;
    Ok(Json(reply.into()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HttpAppendRequest {
    context: HttpRequestContext,
    robot_boot_id: String,
    event_wires: Vec<String>,
    compression: String,
    batch_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct HttpRequestContext {
    #[serde(default)]
    request_id: String,
    #[serde(default)]
    trace_id: String,
    #[serde(default)]
    span_id: String,
    principal_id: String,
    #[serde(default)]
    on_behalf_of_id: String,
    tenant_id: String,
    site_id: String,
    robot_id: String,
    purpose: String,
}

impl HttpRequestContext {
    fn try_into_proto(self) -> Result<RequestContext, HttpError> {
        Ok(RequestContext {
            request_id: decode_optional(
                &self.request_id,
                "context.requestId must be padded base64",
            )?,
            trace_id: decode_optional(&self.trace_id, "context.traceId must be padded base64")?,
            span_id: decode_optional(&self.span_id, "context.spanId must be padded base64")?,
            principal_id: decode(
                &self.principal_id,
                "context.principalId must be padded base64",
            )?,
            on_behalf_of_id: decode_optional(
                &self.on_behalf_of_id,
                "context.onBehalfOfId must be padded base64",
            )?,
            tenant_id: decode(&self.tenant_id, "context.tenantId must be padded base64")?,
            site_id: decode(&self.site_id, "context.siteId must be padded base64")?,
            robot_id: decode(&self.robot_id, "context.robotId must be padded base64")?,
            purpose: self.purpose,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpAppendResponse {
    results: Vec<HttpAppendResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    highest_durable_source_sequence: Option<String>,
    update_hints: Vec<HttpArtifactHint>,
    server_time: String,
}

impl From<AppendReply> for HttpAppendResponse {
    fn from(reply: AppendReply) -> Self {
        let server_time: DateTime<Utc> = reply.server_time.unwrap_or_else(SystemTime::now).into();
        Self {
            results: reply.results.into_iter().map(Into::into).collect(),
            highest_durable_source_sequence: reply
                .highest_durable_source_sequence
                .map(|value| value.to_string()),
            update_hints: reply.update_hints.into_iter().map(Into::into).collect(),
            server_time: server_time.to_rfc3339_opts(SecondsFormat::Nanos, true),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpAppendResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    event_id: Option<String>,
    status: &'static str,
    reason_code: &'static str,
    admission_scope: &'static str,
}

impl From<AppendEventResult> for HttpAppendResult {
    fn from(result: AppendEventResult) -> Self {
        Self {
            event_id: result
                .event_id
                .map(|value| STANDARD.encode(value.as_bytes())),
            status: http_status(result.status),
            reason_code: result
                .reason
                .map_or("EVENT_APPEND_REASON_CODE_UNSPECIFIED", http_reason),
            admission_scope: "EVENT_ADMISSION_SCOPE_LOCAL_DEVELOPMENT_ONLY",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpArtifactHint {
    name: String,
    version: String,
    content_hash: String,
}

impl From<ArtifactVersion> for HttpArtifactHint {
    fn from(hint: ArtifactVersion) -> Self {
        Self {
            name: hint.name,
            version: hint.version,
            content_hash: STANDARD.encode(hint.content_hash),
        }
    }
}

const fn http_status(status: AppendStatus) -> &'static str {
    match status {
        AppendStatus::Accepted => "EVENT_APPEND_STATUS_ACCEPTED",
        AppendStatus::Duplicate => "EVENT_APPEND_STATUS_DUPLICATE",
        AppendStatus::Rejected => "EVENT_APPEND_STATUS_REJECTED",
        AppendStatus::Quarantined => "EVENT_APPEND_STATUS_QUARANTINED",
        AppendStatus::RetryableError => "EVENT_APPEND_STATUS_RETRYABLE_ERROR",
    }
}

const fn http_reason(reason: AppendReason) -> &'static str {
    match reason {
        AppendReason::InvalidEnvelope => "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
        AppendReason::UnknownSchema => "EVENT_APPEND_REASON_CODE_UNKNOWN_SCHEMA",
        AppendReason::IntegrityOrSourceRejected => {
            "EVENT_APPEND_REASON_CODE_INTEGRITY_OR_SOURCE_REJECTED"
        }
        AppendReason::ScopeMismatch => "EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH",
        AppendReason::StalePolicyMatch => "EVENT_APPEND_REASON_CODE_STALE_POLICY_MATCH",
        AppendReason::IdentityConflict => "EVENT_APPEND_REASON_CODE_IDENTITY_CONFLICT",
        AppendReason::StorageUnavailable => "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    reason_code: &'static str,
    human_safe_message: String,
    retryable: bool,
}

struct HttpError {
    status: StatusCode,
    body: ErrorBody,
}

impl HttpError {
    fn from_json_rejection(rejection: &JsonRejection) -> Self {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            Self {
                status: StatusCode::PAYLOAD_TOO_LARGE,
                body: ErrorBody {
                    reason_code: "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
                    human_safe_message: "AppendEvents JSON exceeds 6 MiB".to_owned(),
                    retryable: false,
                },
            }
        } else {
            Self::bad_request("invalid AppendEvents JSON")
        }
    }

    fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            body: ErrorBody {
                reason_code: "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
                human_safe_message: message.into(),
                retryable: false,
            },
        }
    }

    fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: ErrorBody {
                reason_code: "EVENT_APPEND_REASON_CODE_IDEMPOTENCY_CONFLICT",
                human_safe_message: message.into(),
                retryable: false,
            },
        }
    }

    fn from_append(error: AppendError) -> Self {
        let (status, reason_code, retryable) = match error {
            AppendError::MissingRequestContext => (
                StatusCode::UNAUTHORIZED,
                "EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH",
                false,
            ),
            AppendError::ContextMismatch => (
                StatusCode::FORBIDDEN,
                "EVENT_APPEND_REASON_CODE_SCOPE_MISMATCH",
                false,
            ),
            AppendError::SinkUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "EVENT_APPEND_REASON_CODE_STORAGE_UNAVAILABLE",
                true,
            ),
            AppendError::UnsupportedCompression => (
                StatusCode::BAD_REQUEST,
                "EVENT_APPEND_REASON_CODE_UNSUPPORTED_COMPRESSION",
                false,
            ),
            AppendError::BatchHashMismatch => (
                StatusCode::BAD_REQUEST,
                "EVENT_APPEND_REASON_CODE_BATCH_HASH_MISMATCH",
                false,
            ),
            AppendError::BatchTooLarge | AppendError::EventTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
                false,
            ),
            AppendError::InvalidTrustedScope
            | AppendError::InvalidRobotBootId
            | AppendError::EmptyBatch
            | AppendError::TooManyEvents
            | AppendError::InvalidSchemaRegistry => (
                StatusCode::BAD_REQUEST,
                "EVENT_APPEND_REASON_CODE_INVALID_ENVELOPE",
                false,
            ),
        };
        Self {
            status,
            body: ErrorBody {
                reason_code,
                human_safe_message: error.to_string(),
                retryable,
            },
        }
    }
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        (
            self.status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            Json(self.body),
        )
            .into_response()
    }
}

fn decode(value: &str, message: &'static str) -> Result<Vec<u8>, HttpError> {
    STANDARD
        .decode(value)
        .map_err(|_| HttpError::bad_request(message))
}

fn decode_optional(value: &str, message: &'static str) -> Result<Vec<u8>, HttpError> {
    if value.is_empty() {
        Ok(Vec::new())
    } else {
        decode(value, message)
    }
}
