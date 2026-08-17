//! Local Inspector admission for the first durable Evidence-pause command.
//!
//! This module deliberately stops at durable admission. The database function
//! owns authorization/audit/request atomicity; Hub dispatch and Edge outcome
//! recording remain separate append-only paths.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{OriginalUri, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, SecondsFormat, Utc};
use http_body_util::{BodyExt as _, Collected, LengthLimitError, Limited};
use serde::{Deserialize, Serialize, Serializer};
use tokio_postgres::Row;
use uuid::Uuid;

use crate::event_evidence::{constant_time_eq, valid_local_capability};
use crate::ownership::{OwnershipStore, OwnershipStoreError};

pub(crate) const SYNC_CONTROL_CAPABILITY_ENV: &str = "ENGRAM_LOCAL_SYNC_CONTROL_CAPABILITY";
pub(crate) const SYNC_CONTROL_CAPABILITY_HEADER: &str = "x-engram-sync-control-capability";

const IDEMPOTENCY_KEY_HEADER: &str = "idempotency-key";
const CAPABILITY_HASH_CONTEXT: &str = "engram.local-sync-control.http-capability.v1";
const CONTRACT_VERSION: &str = "engram.sync-control/draft-v1";
const ACCESS_PROFILE: &str = "engram.local-sync-control-capability/v1";
const RECEIPT_AUTHORITY: &str = "LOCAL_DEVELOPMENT_ONLY";
const MAX_BODY_BYTES: usize = 1_024;
const MAX_REASON_BYTES: usize = 256;
const MAX_LIFETIME_MILLISECONDS: u64 = 600_000;
const PAUSE_ROUTE_PREFIX: &str = "/v1/sync/";
const PAUSE_ROUTE_MIDDLE: &str = "/boots/";
const PAUSE_ROUTE_SUFFIX: &str = ":pause-evidence";

type PauseAdmissionFuture<'a> =
    Pin<Box<dyn Future<Output = Result<PauseAdmission, SyncControlDataError>> + Send + 'a>>;

/// The small seam between HTTP admission and durable control admission.
pub(crate) trait SyncControlData: Send + Sync {
    fn admit_pause(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
        command: PauseCommand,
    ) -> PauseAdmissionFuture<'_>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PauseCommand {
    control_request_id: Uuid,
    reason: String,
    lifetime_milliseconds: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AdmissionResult {
    Created,
    ExactReplay,
    IdempotencyConflict,
    NotFound,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PauseAdmission {
    pub(crate) admission_result: AdmissionResult,
    pub(crate) control_request_id: Option<Uuid>,
    pub(crate) audit_event_id: Option<Uuid>,
    pub(crate) outcome_id: Option<Uuid>,
    pub(crate) status: Option<String>,
    pub(crate) requested_at: Option<DateTime<Utc>>,
    pub(crate) expires_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SyncControlDataError {
    Unavailable,
    InvalidStoredState,
}

/// `PostgreSQL` adapter for the database-owned atomic admission function.
#[derive(Clone)]
pub(crate) struct PostgresSyncControlData {
    ownership: Arc<OwnershipStore>,
}

impl PostgresSyncControlData {
    #[must_use]
    pub(crate) fn new(ownership: &OwnershipStore) -> Self {
        Self {
            ownership: Arc::new(ownership.clone()),
        }
    }

    async fn admit_pause_inner(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
        command: PauseCommand,
    ) -> Result<PauseAdmission, SyncControlDataError> {
        let mut client = self
            .ownership
            .connect()
            .await
            .map_err(map_ownership_error)?;
        let transaction = client
            .transaction()
            .await
            .map_err(|_| SyncControlDataError::Unavailable)?;
        self.ownership
            .scope_transaction(&transaction)
            .await
            .map_err(map_ownership_error)?;
        let row = transaction
            .query_one(
                "SELECT * FROM engram.admit_sync_pause($1, $2, $3, $4, $5)",
                &[
                    &command.control_request_id,
                    &robot_id,
                    &robot_boot_id,
                    &command.reason,
                    &command.lifetime_milliseconds,
                ],
            )
            .await
            .map_err(|_| SyncControlDataError::Unavailable)?;
        let admission = parse_admission_row(&row)?;
        transaction
            .commit()
            .await
            .map_err(|_| SyncControlDataError::Unavailable)?;
        Ok(admission)
    }
}

impl SyncControlData for PostgresSyncControlData {
    fn admit_pause(
        &self,
        robot_id: Uuid,
        robot_boot_id: Uuid,
        command: PauseCommand,
    ) -> PauseAdmissionFuture<'_> {
        Box::pin(async move {
            self.admit_pause_inner(robot_id, robot_boot_id, command)
                .await
        })
    }
}

fn parse_admission_row(row: &Row) -> Result<PauseAdmission, SyncControlDataError> {
    let admission_result = match row
        .try_get::<_, String>("admission_result")
        .map_err(|_| SyncControlDataError::InvalidStoredState)?
        .as_str()
    {
        "CREATED" => AdmissionResult::Created,
        "EXACT_REPLAY" => AdmissionResult::ExactReplay,
        "IDEMPOTENCY_CONFLICT" => AdmissionResult::IdempotencyConflict,
        "NOT_FOUND" => AdmissionResult::NotFound,
        _ => return Err(SyncControlDataError::InvalidStoredState),
    };
    Ok(PauseAdmission {
        admission_result,
        control_request_id: row
            .try_get("control_request_id")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
        audit_event_id: row
            .try_get("audit_event_id")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
        outcome_id: row
            .try_get("outcome_id")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
        status: row
            .try_get("status")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
        requested_at: row
            .try_get("requested_at")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
        expires_at: row
            .try_get("expires_at")
            .map_err(|_| SyncControlDataError::InvalidStoredState)?,
    })
}

fn map_ownership_error(error: OwnershipStoreError) -> SyncControlDataError {
    match error {
        OwnershipStoreError::Database
        | OwnershipStoreError::InvalidStoredState
        | OwnershipStoreError::Projection => SyncControlDataError::Unavailable,
    }
}

#[derive(Clone)]
pub(crate) struct SyncControlHttpState {
    data: Option<Arc<dyn SyncControlData>>,
    capability_hash: Option<[u8; 32]>,
}

impl SyncControlHttpState {
    #[must_use]
    pub(crate) const fn disabled() -> Self {
        Self {
            data: None,
            capability_hash: None,
        }
    }

    pub(crate) fn validate_capability(capability: &str) -> Result<(), &'static str> {
        if valid_local_capability(capability) {
            Ok(())
        } else {
            Err("sync-control capability must be 32 to 256 printable ASCII bytes")
        }
    }

    pub(crate) fn enabled(
        capability: &str,
        data: Arc<dyn SyncControlData>,
    ) -> Result<Self, &'static str> {
        Self::validate_capability(capability)?;
        Ok(Self {
            data: Some(data),
            capability_hash: Some(blake3::derive_key(
                CAPABILITY_HASH_CONTEXT,
                capability.as_bytes(),
            )),
        })
    }

    fn authorize(&self, capability: &str) -> bool {
        valid_local_capability(capability)
            && self.capability_hash.is_some_and(|expected| {
                constant_time_eq(
                    &blake3::derive_key(CAPABILITY_HASH_CONTEXT, capability.as_bytes()),
                    &expected,
                )
            })
    }
}

pub(crate) fn router(state: SyncControlHttpState) -> Router {
    Router::new()
        .route(
            "/v1/sync/{robot_id}/boots/{boot_action}",
            post(pause_evidence),
        )
        .with_state(state)
        .layer(middleware::from_fn(private_response))
}

async fn pause_evidence(
    State(state): State<SyncControlHttpState>,
    OriginalUri(uri): OriginalUri,
    request: Request,
) -> Result<(StatusCode, Json<PauseResponse>), SyncControlHttpError> {
    // This is intentionally the first operation: do not parse target, query,
    // idempotency, or JSON input before the dedicated capability succeeds.
    let data = authorized_data(&state, request.headers())?;
    if uri.query().is_some() {
        return Err(SyncControlHttpError::invalid());
    }
    require_json_content_type(request.headers())?;
    let control_request_id = parse_idempotency_key(request.headers())?;
    let (robot_id, robot_boot_id) = parse_pause_path(uri.path())?;
    let body = read_limited_body(request).await?;
    let body = decode_pause_body(&body)?;
    let lifetime_milliseconds =
        i64::try_from(body.lifetime_milliseconds).map_err(|_| SyncControlHttpError::invalid())?;
    let command = PauseCommand {
        control_request_id,
        reason: body.reason,
        lifetime_milliseconds,
    };
    let admission = data
        .admit_pause(robot_id, robot_boot_id, command)
        .await
        .map_err(SyncControlHttpError::from_data)?;
    let replayed = admission.admission_result == AdmissionResult::ExactReplay;
    let response = PauseResponse::from_admission(admission, control_request_id, replayed)?;
    Ok((StatusCode::ACCEPTED, Json(response)))
}

fn authorized_data(
    state: &SyncControlHttpState,
    headers: &HeaderMap,
) -> Result<Arc<dyn SyncControlData>, SyncControlHttpError> {
    let capability = one_capability(headers)?;
    if !state.authorize(capability) {
        return Err(SyncControlHttpError::access_denied());
    }
    state
        .data
        .clone()
        .ok_or_else(SyncControlHttpError::not_configured)
}

fn one_capability(headers: &HeaderMap) -> Result<&str, SyncControlHttpError> {
    let mut values = headers.get_all(SYNC_CONTROL_CAPABILITY_HEADER).iter();
    let capability = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty() && !value.contains('\0'))
        .ok_or_else(SyncControlHttpError::access_denied)?;
    if values.next().is_some() {
        return Err(SyncControlHttpError::access_denied());
    }
    Ok(capability)
}

fn parse_idempotency_key(headers: &HeaderMap) -> Result<Uuid, SyncControlHttpError> {
    let mut values = headers.get_all(IDEMPOTENCY_KEY_HEADER).iter();
    let value = values
        .next()
        .and_then(|value| value.to_str().ok())
        .ok_or_else(SyncControlHttpError::invalid)?;
    if values.next().is_some() {
        return Err(SyncControlHttpError::invalid());
    }
    parse_canonical_uuid_v7(value).ok_or_else(SyncControlHttpError::invalid)
}

fn require_json_content_type(headers: &HeaderMap) -> Result<(), SyncControlHttpError> {
    let mut values = headers.get_all(CONTENT_TYPE).iter();
    let value = values
        .next()
        .and_then(|value| value.to_str().ok())
        .ok_or_else(SyncControlHttpError::invalid)?;
    if values.next().is_some() || value != "application/json" {
        return Err(SyncControlHttpError::invalid());
    }
    Ok(())
}

async fn read_limited_body(request: Request) -> Result<Bytes, SyncControlHttpError> {
    Limited::new(request.into_body(), MAX_BODY_BYTES)
        .collect()
        .await
        .map(Collected::to_bytes)
        .map_err(|error| {
            if error.is::<LengthLimitError>() {
                SyncControlHttpError::payload_too_large()
            } else {
                SyncControlHttpError::unavailable()
            }
        })
}

fn parse_pause_path(path: &str) -> Result<(Uuid, Uuid), SyncControlHttpError> {
    let rest = path
        .strip_prefix(PAUSE_ROUTE_PREFIX)
        .ok_or_else(SyncControlHttpError::invalid)?;
    let (robot_id, boot_with_suffix) = rest
        .split_once(PAUSE_ROUTE_MIDDLE)
        .ok_or_else(SyncControlHttpError::invalid)?;
    let robot_boot_id = boot_with_suffix
        .strip_suffix(PAUSE_ROUTE_SUFFIX)
        .ok_or_else(SyncControlHttpError::invalid)?;
    Ok((
        parse_canonical_uuid_v7(robot_id).ok_or_else(SyncControlHttpError::invalid)?,
        parse_canonical_uuid_v7(robot_boot_id).ok_or_else(SyncControlHttpError::invalid)?,
    ))
}

fn parse_canonical_uuid_v7(value: &str) -> Option<Uuid> {
    let uuid = Uuid::parse_str(value).ok()?;
    is_uuid_v7(uuid)
        .then_some(uuid)
        .filter(|uuid| uuid.to_string() == value)
}

fn is_uuid_v7(value: Uuid) -> bool {
    let bytes = value.as_bytes();
    bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PauseBody {
    reason: String,
    lifetime_milliseconds: u64,
}

fn decode_pause_body(bytes: &[u8]) -> Result<PauseBody, SyncControlHttpError> {
    if bytes.is_empty() {
        return Err(SyncControlHttpError::invalid());
    }
    if bytes.len() > MAX_BODY_BYTES {
        return Err(SyncControlHttpError::payload_too_large());
    }
    let body: PauseBody =
        serde_json::from_slice(bytes).map_err(|_| SyncControlHttpError::invalid())?;
    if body.lifetime_milliseconds == 0
        || body.lifetime_milliseconds > MAX_LIFETIME_MILLISECONDS
        || !valid_reason(&body.reason)
    {
        return Err(SyncControlHttpError::invalid());
    }
    Ok(body)
}

fn valid_reason(reason: &str) -> bool {
    let bytes = reason.as_bytes();
    (1..=MAX_REASON_BYTES).contains(&bytes.len())
        && reason.trim() == reason
        && bytes.iter().all(|byte| (0x20..=0x7e).contains(byte))
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
struct PauseResponse {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    receipt_authority: &'static str,
    control_request_id: Uuid,
    audit_event_id: Uuid,
    outcome_id: Option<Uuid>,
    status: String,
    #[serde(serialize_with = "serialize_millisecond_utc")]
    requested_at: DateTime<Utc>,
    #[serde(serialize_with = "serialize_millisecond_utc")]
    expires_at: DateTime<Utc>,
    replayed: bool,
}

fn serialize_millisecond_utc<S>(value: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    serializer.serialize_str(&value.to_rfc3339_opts(SecondsFormat::Millis, true))
}

impl PauseResponse {
    fn from_admission(
        admission: PauseAdmission,
        requested_id: Uuid,
        replayed: bool,
    ) -> Result<Self, SyncControlHttpError> {
        match admission.admission_result {
            AdmissionResult::IdempotencyConflict => {
                return Err(SyncControlHttpError::idempotency_conflict())
            }
            AdmissionResult::NotFound => return Err(SyncControlHttpError::not_found()),
            AdmissionResult::Created | AdmissionResult::ExactReplay => {}
        }
        let control_request_id = admission
            .control_request_id
            .filter(|value| *value == requested_id && is_uuid_v7(*value))
            .ok_or_else(SyncControlHttpError::invalid_stored_state)?;
        let audit_event_id = admission
            .audit_event_id
            .filter(|value| is_uuid_v7(*value))
            .ok_or_else(SyncControlHttpError::invalid_stored_state)?;
        if let Some(outcome_id) = admission.outcome_id {
            if !is_uuid_v7(outcome_id) {
                return Err(SyncControlHttpError::invalid_stored_state());
            }
        }
        let requested_at = admission
            .requested_at
            .ok_or_else(SyncControlHttpError::invalid_stored_state)?;
        let expires_at = admission
            .expires_at
            .ok_or_else(SyncControlHttpError::invalid_stored_state)?;
        if !valid_admission_window(requested_at, expires_at) {
            return Err(SyncControlHttpError::invalid_stored_state());
        }
        let status = admission
            .status
            .unwrap_or_else(|| "PENDING_EDGE_CONTACT".to_owned());
        if !valid_status(&status) {
            return Err(SyncControlHttpError::invalid_stored_state());
        }
        Ok(Self {
            contract_version: CONTRACT_VERSION,
            authority_evaluated: false,
            access_profile: ACCESS_PROFILE,
            receipt_authority: RECEIPT_AUTHORITY,
            control_request_id,
            audit_event_id,
            outcome_id: admission.outcome_id,
            status,
            requested_at,
            expires_at,
            replayed,
        })
    }
}

fn valid_admission_window(requested_at: DateTime<Utc>, expires_at: DateTime<Utc>) -> bool {
    if !requested_at
        .timestamp_subsec_nanos()
        .is_multiple_of(1_000_000)
        || !expires_at
            .timestamp_subsec_nanos()
            .is_multiple_of(1_000_000)
    {
        return false;
    }
    let lifetime = expires_at.signed_duration_since(requested_at);
    lifetime > chrono::TimeDelta::zero()
        && lifetime <= chrono::TimeDelta::milliseconds(MAX_LIFETIME_MILLISECONDS.cast_signed())
}

fn valid_status(status: &str) -> bool {
    matches!(
        status,
        "PENDING_EDGE_CONTACT"
            | "DISPATCHED"
            | "APPLIED"
            | "REJECTED"
            | "SUPERSEDED"
            | "EXPIRED"
            | "UNSUPPORTED"
    )
}

#[derive(Debug, Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    retryable: bool,
    trace_id: Option<String>,
    related_object_ids: Vec<String>,
    reason_code: Option<String>,
    suggested_recovery: &'static str,
}

#[derive(Debug)]
struct SyncControlHttpError {
    status: StatusCode,
    body: Box<ErrorEnvelope>,
}

impl SyncControlHttpError {
    fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
        retryable: bool,
        suggested_recovery: &'static str,
    ) -> Self {
        Self {
            status,
            body: Box::new(ErrorEnvelope {
                error: ErrorBody {
                    code,
                    message,
                    retryable,
                    trace_id: None,
                    related_object_ids: Vec::new(),
                    reason_code: None,
                    suggested_recovery,
                },
            }),
        }
    }

    fn invalid() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_INVALID_ARGUMENT",
            "sync-control request is invalid",
            false,
            "Correct the request and retry.",
        )
    }

    fn access_denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_SYNC_CONTROL_ACCESS_DENIED",
            "sync-control access was denied",
            false,
            "Present the configured local sync-control capability.",
        )
    }

    fn not_configured() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_NOT_CONFIGURED",
            "sync-control admission is not configured",
            false,
            "Configure the accepted local sync-control adapter and restart.",
        )
    }

    fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "ENGRAM_NOT_FOUND",
            "synchronization target is unavailable in the current scope",
            false,
            "Check the scoped robot boot and retry.",
        )
    }

    fn idempotency_conflict() -> Self {
        Self::new(
            StatusCode::CONFLICT,
            "ENGRAM_IDEMPOTENCY_CONFLICT",
            "the command ID is already bound to different request content",
            false,
            "Use a new command ID or retry the original request unchanged.",
        )
    }

    fn payload_too_large() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "ENGRAM_RESOURCE_LIMIT",
            "sync-control request exceeds the local body limit",
            false,
            "Reduce the request body and retry.",
        )
    }

    fn unavailable() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_SYNC_CONTROL_UNAVAILABLE",
            "sync-control admission is temporarily unavailable",
            true,
            "Retry the identical request after the durable store recovers.",
        )
    }

    fn invalid_stored_state() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ENGRAM_INTERNAL",
            "sync-control durable state is invalid",
            false,
            "Inspect the durable control history before retrying.",
        )
    }

    fn from_data(error: SyncControlDataError) -> Self {
        match error {
            SyncControlDataError::Unavailable => Self::unavailable(),
            SyncControlDataError::InvalidStoredState => Self::invalid_stored_state(),
        }
    }
}

impl IntoResponse for SyncControlHttpError {
    fn into_response(self) -> Response {
        let mut response = (self.status, Json(*self.body)).into_response();
        response.headers_mut().insert(
            CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

async fn private_response(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        VARY,
        HeaderValue::from_static("X-Engram-Sync-Control-Capability"),
    );
    response
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use serde_json::{json, Value};
    use tower::ServiceExt as _;

    use super::*;

    const CAPABILITY: &str = "local-sync-control-capability-0123456789abcdef";
    const MEMORY_CAPABILITY: &str = "local-memory-capability-0123456789abcdef";
    const ROBOT_ID: &str = "01950000-0000-7000-8000-000000000901";
    const ROBOT_BOOT_ID: &str = "01950000-0000-7000-8000-000000000902";
    const CONTROL_REQUEST_ID: &str = "01950000-0000-7000-8000-000000000903";
    const AUDIT_EVENT_ID: &str = "01950000-0000-7000-8000-000000000904";
    const OUTCOME_ID: &str = "01950000-0000-7000-8000-000000000905";

    struct FixtureData {
        calls: Arc<AtomicUsize>,
        admission: PauseAdmission,
    }

    impl SyncControlData for FixtureData {
        fn admit_pause(
            &self,
            _robot_id: Uuid,
            _robot_boot_id: Uuid,
            _command: PauseCommand,
        ) -> PauseAdmissionFuture<'_> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let admission = self.admission.clone();
            Box::pin(async move { Ok(admission) })
        }
    }

    fn uuid(value: &str) -> Uuid {
        Uuid::parse_str(value).expect("fixture UUID")
    }

    fn admission(result: AdmissionResult) -> PauseAdmission {
        PauseAdmission {
            admission_result: result,
            control_request_id: Some(uuid(CONTROL_REQUEST_ID)),
            audit_event_id: Some(uuid(AUDIT_EVENT_ID)),
            outcome_id: None,
            status: Some("PENDING_EDGE_CONTACT".to_owned()),
            requested_at: Some(
                DateTime::parse_from_rfc3339("2026-08-17T00:00:00.000Z")
                    .expect("fixture timestamp")
                    .with_timezone(&Utc),
            ),
            expires_at: Some(
                DateTime::parse_from_rfc3339("2026-08-17T00:10:00.000Z")
                    .expect("fixture timestamp")
                    .with_timezone(&Utc),
            ),
        }
    }

    fn test_router(result: AdmissionResult) -> (Router, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let data = FixtureData {
            calls: calls.clone(),
            admission: admission(result),
        };
        (
            router(SyncControlHttpState::enabled(CAPABILITY, Arc::new(data)).unwrap()),
            calls,
        )
    }

    fn authorized_request(body: &Value) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(format!(
                "/v1/sync/{ROBOT_ID}/boots/{ROBOT_BOOT_ID}:pause-evidence"
            ))
            .header(SYNC_CONTROL_CAPABILITY_HEADER, CAPABILITY)
            .header(IDEMPOTENCY_KEY_HEADER, CONTROL_REQUEST_ID)
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).expect("fixture JSON")))
            .expect("fixture request")
    }

    async fn json_body(response: Response) -> Value {
        let bytes = to_bytes(response.into_body(), 64 * 1024)
            .await
            .expect("response body");
        serde_json::from_slice(&bytes).expect("JSON response")
    }

    fn assert_private(response: &Response) {
        assert_eq!(
            response.headers().get(CACHE_CONTROL),
            Some(&HeaderValue::from_static("no-store"))
        );
        assert_eq!(
            response.headers().get(VARY),
            Some(&HeaderValue::from_static(
                "X-Engram-Sync-Control-Capability"
            ))
        );
    }

    #[tokio::test]
    async fn capability_precedes_malformed_input_and_data_access() {
        let (app, calls) = test_router(AdmissionResult::Created);
        for request in [
            Request::builder()
                .method("POST")
                .uri("/v1/sync/not-a-uuid/boots/not-a-uuid:pause-evidence?unexpected=1")
                .body(Body::from("not-json"))
                .expect("missing capability request"),
            Request::builder()
                .method("POST")
                .uri("/v1/sync/not-a-uuid/boots/not-a-uuid:pause-evidence")
                .header(SYNC_CONTROL_CAPABILITY_HEADER, MEMORY_CAPABILITY)
                .body(Body::from("not-json"))
                .expect("wrong capability request"),
            Request::builder()
                .method("POST")
                .uri("/v1/sync/not-a-uuid/boots/not-a-uuid:pause-evidence")
                .header(SYNC_CONTROL_CAPABILITY_HEADER, CAPABILITY)
                .header(SYNC_CONTROL_CAPABILITY_HEADER, CAPABILITY)
                .body(Body::from("not-json"))
                .expect("duplicate capability request"),
        ] {
            let response = app.clone().oneshot(request).await.expect("response");
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            assert_eq!(
                response.headers().get(CONTENT_TYPE),
                Some(&HeaderValue::from_static("application/problem+json"))
            );
            assert_eq!(
                json_body(response).await["error"]["code"],
                "ENGRAM_SYNC_CONTROL_ACCESS_DENIED"
            );
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn valid_capability_reaches_validation_before_data_access() {
        let (app, calls) = test_router(AdmissionResult::Created);
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!(
                        "/v1/sync/{ROBOT_ID}/boots/{ROBOT_BOOT_ID}:pause-evidence?unexpected=1"
                    ))
                    .header(SYNC_CONTROL_CAPABILITY_HEADER, CAPABILITY)
                    .header(IDEMPOTENCY_KEY_HEADER, CONTROL_REQUEST_ID)
                    .body(Body::from("not-json"))
                    .expect("malformed request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn pause_admission_returns_stable_receipt_and_private_headers() {
        let (app, calls) = test_router(AdmissionResult::Created);
        let response = app
            .oneshot(authorized_request(&json!({
                "reason": "operator requested bounded Evidence pause",
                "lifetime_milliseconds": 600_000
            })))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        assert_private(&response);
        let body = json_body(response).await;
        assert_eq!(body["contract_version"], CONTRACT_VERSION);
        assert_eq!(body["authority_evaluated"], false);
        assert_eq!(body["access_profile"], ACCESS_PROFILE);
        assert_eq!(body["receipt_authority"], RECEIPT_AUTHORITY);
        assert_eq!(body["control_request_id"], CONTROL_REQUEST_ID);
        assert_eq!(body["audit_event_id"], AUDIT_EVENT_ID);
        assert_eq!(body["outcome_id"], Value::Null);
        assert_eq!(body["status"], "PENDING_EDGE_CONTACT");
        assert_eq!(body["requested_at"], "2026-08-17T00:00:00.000Z");
        assert_eq!(body["expires_at"], "2026-08-17T00:10:00.000Z");
        assert_eq!(body["replayed"], false);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn exact_replay_is_accepted_without_new_identity() {
        let (app, calls) = test_router(AdmissionResult::ExactReplay);
        let response = app
            .oneshot(authorized_request(&json!({
                "reason": "operator requested bounded Evidence pause",
                "lifetime_milliseconds": 1
            })))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        assert_private(&response);
        let body = json_body(response).await;
        assert_eq!(body["replayed"], true);
        assert_eq!(body["control_request_id"], CONTROL_REQUEST_ID);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn validates_idempotency_path_body_and_reason_bounds() {
        let cases = [
            (
                "uppercase idempotency key",
                "01950000-0000-7000-8000-00000000090A".to_owned(),
                json!({"reason":"ok","lifetime_milliseconds":1}),
            ),
            (
                "non-v7 idempotency key",
                "01950000-0000-4000-8000-000000000903".to_owned(),
                json!({"reason":"ok","lifetime_milliseconds":1}),
            ),
            (
                "unknown body field",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":"ok","lifetime_milliseconds":1,"extra":true}),
            ),
            (
                "zero lifetime",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":"ok","lifetime_milliseconds":0}),
            ),
            (
                "too-long lifetime",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":"ok","lifetime_milliseconds":600_001}),
            ),
            (
                "empty reason",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":"","lifetime_milliseconds":1}),
            ),
            (
                "leading reason whitespace",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":" ok","lifetime_milliseconds":1}),
            ),
            (
                "newline reason",
                CONTROL_REQUEST_ID.to_owned(),
                json!({"reason":"bad\nreason","lifetime_milliseconds":1}),
            ),
        ];
        for (name, idempotency_key, body) in cases {
            let (app, calls) = test_router(AdmissionResult::Created);
            let mut request = authorized_request(&body);
            request.headers_mut().insert(
                IDEMPOTENCY_KEY_HEADER,
                HeaderValue::from_str(&idempotency_key).expect(name),
            );
            let response = app.oneshot(request).await.expect(name);
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{name}");
            assert_private(&response);
            assert_eq!(calls.load(Ordering::SeqCst), 0, "{name}");
        }

        let (app, calls) = test_router(AdmissionResult::Created);
        let response = app
            .oneshot(authorized_request(&json!({
                "reason": "x".repeat(1_024),
                "lifetime_milliseconds": 1
            })))
            .await
            .expect("oversize request");
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_private(&response);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        let (app, calls) = test_router(AdmissionResult::Created);
        let mut request = authorized_request(&json!({
            "reason": "bounded pause",
            "lifetime_milliseconds": 1
        }));
        request
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static("text/plain"));
        let response = app.oneshot(request).await.expect("content-type response");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_private(&response);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn maps_database_admission_results_to_typed_errors() {
        for (result, status, code) in [
            (
                AdmissionResult::IdempotencyConflict,
                StatusCode::CONFLICT,
                "ENGRAM_IDEMPOTENCY_CONFLICT",
            ),
            (
                AdmissionResult::NotFound,
                StatusCode::NOT_FOUND,
                "ENGRAM_NOT_FOUND",
            ),
        ] {
            let (app, calls) = test_router(result);
            let response = app
                .oneshot(authorized_request(&json!({
                    "reason": "bounded pause",
                    "lifetime_milliseconds": 1
                })))
                .await
                .expect("response");
            assert_eq!(response.status(), status);
            assert_private(&response);
            assert_eq!(json_body(response).await["error"]["code"], code);
            assert_eq!(calls.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn capability_configuration_is_separate_and_bounded() {
        assert!(SyncControlHttpState::validate_capability(CAPABILITY).is_ok());
        assert!(SyncControlHttpState::validate_capability(MEMORY_CAPABILITY).is_ok());
        for invalid in ["", "too-short", "contains a space capability 123456789"] {
            assert!(SyncControlHttpState::validate_capability(invalid).is_err());
        }
        assert_ne!(
            CAPABILITY_HASH_CONTEXT,
            "engram.local-memory-inspector.read-capability.v1"
        );
    }

    #[test]
    fn response_can_include_a_terminal_outcome_id() {
        let mut value = admission(AdmissionResult::Created);
        value.outcome_id = Some(uuid(OUTCOME_ID));
        value.status = Some("APPLIED".to_owned());
        let response = PauseResponse::from_admission(value, uuid(CONTROL_REQUEST_ID), false)
            .expect("valid terminal receipt");
        assert_eq!(response.outcome_id, Some(uuid(OUTCOME_ID)));
        assert_eq!(response.status, "APPLIED");
    }

    #[test]
    fn response_rejects_noncanonical_or_invalid_durable_time_windows() {
        let cases = [
            (
                "sub-millisecond request time",
                "2026-08-17T00:00:00.000001Z",
                "2026-08-17T00:00:01.000Z",
            ),
            (
                "non-increasing expiry",
                "2026-08-17T00:00:00.000Z",
                "2026-08-17T00:00:00.000Z",
            ),
            (
                "expiry beyond ten minutes",
                "2026-08-17T00:00:00.000Z",
                "2026-08-17T00:10:00.001Z",
            ),
        ];
        for (name, requested_at, expires_at) in cases {
            let mut value = admission(AdmissionResult::Created);
            value.requested_at = Some(
                DateTime::parse_from_rfc3339(requested_at)
                    .expect(name)
                    .with_timezone(&Utc),
            );
            value.expires_at = Some(
                DateTime::parse_from_rfc3339(expires_at)
                    .expect(name)
                    .with_timezone(&Utc),
            );
            assert!(
                PauseResponse::from_admission(value, uuid(CONTROL_REQUEST_ID), false).is_err(),
                "{name}"
            );
        }
    }
}
