//! Same-origin scoped mission transport for authenticated local model drivers.

#[path = "mission_codec.rs"]
mod codec;
#[path = "mission_planning.rs"]
mod planning;

use std::collections::BTreeSet;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use axum::body::to_bytes;
use axum::extract::{OriginalUri, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use engram_core::demo::{self, ErrorCode, ProcessRole, Scope};
use engram_hub::mission::{AuthenticatedActor, GatewaySession, MissionStore};
use engram_mission::{valid_id, valid_name, MissionError};
use tokio::sync::{watch, Mutex, Semaphore};
use uuid::Uuid;

use super::{hex_digest, one_header, private_headers, valid_scope};

const MAX_REQUEST_BYTES: usize = 32_768;
const MAX_RESPONSE_BYTES: usize = 65_536;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Trusted launcher input, never accepted as request JSON.
pub struct MissionSessionConfig {
    pub actor_id: Uuid,
    pub role: ProcessRole,
    pub generation: u64,
    pub bearer_token: String,
    pub expires_at: Instant,
}

/// One fixed mission/run and its explicitly authenticated local drivers.
pub struct MissionApiConfig {
    pub origin: String,
    pub scope: Scope,
    pub sessions: Vec<MissionSessionConfig>,
}

/// Fresh authenticated native reply, sampled during the current skill request.
pub struct GatewayClockSample {
    pub session: GatewaySession,
    pub sampled_at: Instant,
}

pub type GatewayClockFuture<'a> =
    Pin<Box<dyn Future<Output = Result<GatewayClockSample, MissionError>> + Send + 'a>>;

/// The implementation must perform a new authenticated gateway request for
/// every call; it cannot return a cached/precomputed session or model data.
pub trait GatewayClockSource: Send + Sync {
    fn sample(&self) -> GatewayClockFuture<'_>;
}

/// Trusted launcher revocation; dropping the last handle also closes a session.
#[derive(Clone)]
pub struct MissionSessionRevoker {
    revoked: watch::Sender<bool>,
}
impl MissionSessionRevoker {
    pub fn revoke(&self) {
        self.revoked.send_replace(true);
    }
}

struct RateWindow {
    started: Instant,
    requests: u32,
}
struct Session {
    actor: AuthenticatedActor,
    role: ProcessRole,
    token_hash: blake3::Hash,
    expires_at: Instant,
    revoked: watch::Receiver<bool>,
    rate: StdMutex<RateWindow>,
    slots: Semaphore,
}
struct Binding {
    origin: String,
    host: String,
    scope: Scope,
    sessions: Vec<Arc<Session>>,
    owner: Arc<Mutex<MissionStore<'static>>>,
    gateway: Arc<dyn GatewayClockSource>,
    slots: Semaphore,
    planning: Option<demo::ConstructionPlanNominalInputs>,
}

/// Bounded local-driver sessions, without raw tokens or browser authority.
#[derive(Clone)]
pub struct MissionApiState(Arc<Binding>);

/// Stable value-free transport errors; never raw input or database diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissionApiError {
    code: ErrorCode,
    reason: &'static str,
}
#[derive(Clone, Copy)]
struct Refusal {
    code: ErrorCode,
    correlation: Uuid,
}
impl MissionApiError {
    fn code(code: ErrorCode) -> Self {
        Self {
            code,
            reason: code.as_str_name(),
        }
    }
    fn invalid() -> Self {
        Self::code(ErrorCode::InvalidArgument)
    }
    fn denied() -> Self {
        Self::code(ErrorCode::ScopeDenied)
    }
    fn unavailable() -> Self {
        Self::code(ErrorCode::DependencyFailed)
    }
    fn budget() -> Self {
        Self {
            code: ErrorCode::BudgetExhausted,
            reason: "RESPONSE_BUDGET_TOO_SMALL",
        }
    }
}
impl std::fmt::Display for MissionApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason)
    }
}
impl std::error::Error for MissionApiError {}
impl From<MissionError> for MissionApiError {
    fn from(value: MissionError) -> Self {
        match value {
            MissionError::InvalidArgument => Self::invalid(),
            MissionError::ScopeDenied | MissionError::AdmissionDenied => Self::denied(),
            MissionError::StaleGeneration => Self {
                code: ErrorCode::StaleRevision,
                reason: "STALE_GENERATION",
            },
            MissionError::StaleRevision => Self::code(ErrorCode::StaleRevision),
            MissionError::ResourceBusy => Self::code(ErrorCode::ResourceBusy),
            MissionError::IdempotencyConflict => Self::code(ErrorCode::IdempotencyConflict),
            MissionError::ResponseBudgetExceeded => Self::budget(),
            MissionError::InvalidStoredState | MissionError::Database => Self::unavailable(),
        }
    }
}
impl IntoResponse for MissionApiError {
    fn into_response(self) -> Response {
        let (status, retryable) = match self.code {
            ErrorCode::InvalidArgument | ErrorCode::BudgetExhausted => {
                (StatusCode::BAD_REQUEST, false)
            }
            ErrorCode::ScopeDenied => (StatusCode::FORBIDDEN, false),
            ErrorCode::StaleRevision | ErrorCode::IdempotencyConflict => {
                (StatusCode::CONFLICT, false)
            }
            ErrorCode::ResourceBusy | ErrorCode::RateLimited => {
                (StatusCode::TOO_MANY_REQUESTS, true)
            }
            _ => (StatusCode::SERVICE_UNAVAILABLE, true),
        };
        let correlation = Uuid::now_v7();
        let message = demo::Error {
            code: self.code as i32,
            retryable,
            correlation_id: correlation.as_bytes().to_vec(),
            reason: self.reason.into(),
        };
        let bytes = codec::encode(&message, 1024)
            .expect("compiled Error descriptor and bounded value-free error");
        let mut response = json_response(status, bytes);
        response.extensions_mut().insert(Refusal {
            code: self.code,
            correlation,
        });
        mission_headers(&mut response);
        response
    }
}

impl MissionApiState {
    /// Install explicit sessions and the existing concrete owner. The dedicated
    /// listener must bind this exact numeric-loopback origin. This constructor
    /// never admits a source, creates a mission, or activates a policy.
    ///
    /// # Errors
    /// Invalid scope, role, identity, credential or lifetime fails closed.
    pub fn open(
        config: MissionApiConfig,
        owner: Arc<Mutex<MissionStore<'static>>>,
        gateway: Arc<dyn GatewayClockSource>,
    ) -> Result<(Self, Vec<MissionSessionRevoker>), MissionApiError> {
        Self::open_configured(config, owner, gateway, None)
    }

    /// Install launcher-authenticated nominal qualification, never model JSON.
    /// Owner admission rechecks its digest and current active manifests.
    /// # Errors
    /// Invalid session configuration fails closed as for `open`.
    pub fn open_with_planning(
        config: MissionApiConfig,
        owner: Arc<Mutex<MissionStore<'static>>>,
        gateway: Arc<dyn GatewayClockSource>,
        nominal: demo::ConstructionPlanNominalInputs,
    ) -> Result<(Self, Vec<MissionSessionRevoker>), MissionApiError> {
        Self::open_configured(config, owner, gateway, Some(nominal))
    }

    fn open_configured(
        config: MissionApiConfig,
        owner: Arc<Mutex<MissionStore<'static>>>,
        gateway: Arc<dyn GatewayClockSource>,
        planning: Option<demo::ConstructionPlanNominalInputs>,
    ) -> Result<(Self, Vec<MissionSessionRevoker>), MissionApiError> {
        codec::check_descriptor()?;
        let host = config
            .origin
            .strip_prefix("http://")
            .ok_or_else(MissionApiError::invalid)?;
        let address: SocketAddr = host.parse().map_err(|_| MissionApiError::invalid())?;
        if !address.ip().is_loopback()
            || address.port() == 0
            || address.to_string() != host
            || !valid_scope(&config.scope)
            || config.sessions.is_empty()
            || config.sessions.len() > 16
        {
            return Err(MissionApiError::invalid());
        }
        let now = Instant::now();
        let mut tokens = BTreeSet::new();
        let mut actors = BTreeSet::new();
        let mut sessions = Vec::new();
        let mut revokers = Vec::new();
        for session in config.sessions {
            let lifetime = session.expires_at.checked_duration_since(now);
            if !valid_id(session.actor_id)
                || session.generation == 0
                || !matches!(session.role, ProcessRole::Supervisor | ProcessRole::Worker)
                || !hex_digest(&session.bearer_token)
                || lifetime.is_none_or(|d| d.is_zero() || d > Duration::from_mins(30))
                || !tokens.insert(token_hash(&session.bearer_token).as_bytes().to_owned())
                || !actors.insert(session.actor_id)
            {
                return Err(MissionApiError::invalid());
            }
            let actor = AuthenticatedActor::from_authenticated_session(
                Uuid::from_slice(&config.scope.tenant_id)
                    .map_err(|_| MissionApiError::invalid())?,
                Uuid::from_slice(&config.scope.site_id).map_err(|_| MissionApiError::invalid())?,
                config.scope.purpose.clone(),
                session.actor_id,
                session.role,
                session.generation,
            )?;
            let (revoked, receiver) = watch::channel(false);
            sessions.push(Arc::new(Session {
                actor,
                role: session.role,
                token_hash: token_hash(&session.bearer_token),
                expires_at: session.expires_at,
                revoked: receiver,
                rate: StdMutex::new(RateWindow {
                    started: now,
                    requests: 0,
                }),
                slots: Semaphore::new(2),
            }));
            revokers.push(MissionSessionRevoker { revoked });
        }
        Ok((
            Self(Arc::new(Binding {
                host: host.into(),
                origin: config.origin,
                scope: config.scope,
                sessions,
                owner,
                gateway,
                planning,
                slots: Semaphore::new(8),
            })),
            revokers,
        ))
    }

    fn authorize(
        &self,
        headers: &HeaderMap,
        method: &Method,
    ) -> Result<Arc<Session>, MissionApiError> {
        if headers
            .iter()
            .map(|(k, v)| k.as_str().len() + v.len())
            .sum::<usize>()
            > 8192
            || headers.contains_key("cookie")
            || headers
                .keys()
                .any(|name| name.as_str().starts_with("x-engram-"))
            || one_header(headers, "host") != Some(self.0.host.as_str())
            || (*method == Method::POST || headers.contains_key("origin"))
                && one_header(headers, "origin") != Some(self.0.origin.as_str())
            || headers.contains_key("sec-fetch-site")
                && one_header(headers, "sec-fetch-site") != Some("same-origin")
        {
            return Err(MissionApiError::denied());
        }
        let credential = one_header(headers, "authorization")
            .and_then(|value| value.strip_prefix("Bearer "))
            .filter(|value| hex_digest(value))
            .ok_or_else(MissionApiError::denied)?;
        let digest = token_hash(credential);
        let session = self
            .0
            .sessions
            .iter()
            .find(|s| s.token_hash == digest)
            .ok_or_else(MissionApiError::denied)?
            .clone();
        if Instant::now() >= session.expires_at
            || *session.revoked.borrow()
            || session.revoked.has_changed().is_err()
        {
            return Err(MissionApiError::denied());
        }
        let mut rate = session
            .rate
            .lock()
            .map_err(|_| MissionApiError::unavailable())?;
        if rate.started.elapsed() >= Duration::from_secs(1) {
            rate.started = Instant::now();
            rate.requests = 0;
        }
        if rate.requests >= 16 {
            return Err(MissionApiError::code(ErrorCode::RateLimited));
        }
        rate.requests += 1;
        drop(rate);
        Ok(session)
    }
}

/// Mount without wildcard CORS; presentation cookies never authorize this router.
pub fn router(state: MissionApiState) -> Router {
    Router::new()
        .route("/v0/swarm/missions/{id}/context", get(projection))
        .route("/v0/swarm/missions/{id}/results", get(projection))
        .route(
            "/v0/swarm/missions/{id}/plans/context",
            get(planning::context),
        )
        .route(
            "/v0/swarm/missions/{id}/plans:propose",
            post(planning::mutation),
        )
        .route(
            "/v0/swarm/missions/{id}/plans/{plan}",
            post(planning::mutation),
        )
        .route(
            "/v0/swarm/missions/{id}/assignments:request",
            post(mutation),
        )
        .route("/v0/swarm/missions/{id}/skills:request", post(mutation))
        .route(
            "/v0/swarm/missions/{id}/cooperative:consent",
            post(mutation),
        )
        .fallback(|| async { MissionApiError::invalid() })
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}
// JSON expands protobuf fields; retain whole visible tasks from the same owner cut.
// A removed suffix remains reachable through the last retained task cursor.
fn encode_context_page(
    context: &mut demo::MissionContext,
    limit: usize,
) -> Result<Vec<u8>, MissionApiError> {
    loop {
        match codec::encode(context, limit) {
            Ok(bytes) => return Ok(bytes),
            Err(error) if error == MissionApiError::budget() && context.tasks.len() > 1 => {
                context.tasks.pop();
                context.has_more = true;
                context.next_task_name.clone_from(
                    &context
                        .tasks
                        .last()
                        .ok_or_else(MissionApiError::unavailable)?
                        .task_name,
                );
            }
            Err(error) => return Err(error),
        }
    }
}

async fn projection(
    State(state): State<MissionApiState>,
    Extension(session): Extension<Arc<Session>>,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, MissionApiError> {
    let mission =
        Uuid::from_slice(&state.0.scope.mission_id).map_err(|_| MissionApiError::invalid())?;
    let prefix = format!("/v0/swarm/missions/{mission}/");
    let operation = uri
        .path()
        .strip_prefix(&prefix)
        .ok_or_else(MissionApiError::denied)?;
    let (bytes, scope) = match operation {
        "context" => {
            let query: demo::MissionContextRequest =
                codec::decode_query(&uri, &state.0.scope.mission_id)?;
            let mut context = state
                .0
                .owner
                .lock()
                .await
                .read_context(&session.actor, &query)
                .await?;
            (
                encode_context_page(&mut context, response_limit(query.max_response_bytes))?,
                context.scope,
            )
        }
        "results" => {
            let query: demo::MissionResultRequest =
                codec::decode_query(&uri, &state.0.scope.mission_id)?;
            let result = state
                .0
                .owner
                .lock()
                .await
                .read_result(&session.actor, &query)
                .await?;
            (
                codec::encode(&result, response_limit(query.max_response_bytes))?,
                result.scope,
            )
        }
        _ => return Err(MissionApiError::invalid()),
    };
    if scope.as_ref() != Some(&state.0.scope) {
        return Err(MissionApiError::unavailable());
    }
    Ok(json_response(StatusCode::OK, bytes))
}
fn response_limit(requested: u32) -> usize {
    if requested == 0 {
        32_768
    } else {
        (requested as usize).min(MAX_RESPONSE_BYTES)
    }
}
async fn guard(State(state): State<MissionApiState>, mut request: Request, next: Next) -> Response {
    let method = if request.method() == Method::GET {
        "GET"
    } else if request.method() == Method::POST {
        "POST"
    } else {
        "OTHER"
    };
    let route = match request.uri().path().rsplit('/').next() {
        Some("context") => "context",
        Some("results") => "results",
        Some("assignments:request") => "assignment",
        Some("skills:request") => "skill",
        Some("cooperative:consent") => "consent",
        Some("plans:propose") => "plan-propose",
        Some(value) if value.ends_with(":accept") => "plan-accept",
        _ => "unknown",
    };
    let mut role = None;
    let result = async {
        let session = state.authorize(request.headers(), request.method())?;
        role = Some(session.role);
        let body_length = if request.headers().contains_key("content-length") {
            let text = one_header(request.headers(), "content-length")
                .ok_or_else(MissionApiError::invalid)?;
            let length = text
                .parse::<usize>()
                .map_err(|_| MissionApiError::invalid())?;
            if length.to_string() != text {
                return Err(MissionApiError::invalid());
            }
            length
        } else {
            0
        };
        if !matches!(
            (method, route),
            ("GET", "context" | "results")
                | (
                    "POST",
                    "assignment" | "skill" | "consent" | "plan-propose" | "plan-accept"
                )
        ) || request.uri().scheme().is_some()
            || request.uri().authority().is_some()
            || request.uri().to_string().len() > 4096
            || body_length > MAX_REQUEST_BYTES
            || method == "GET" && body_length != 0
            || request.headers().contains_key("transfer-encoding")
            || request.headers().contains_key("content-encoding")
            || request.headers().contains_key("range")
        {
            return Err(MissionApiError::invalid());
        }
        let _global = state
            .0
            .slots
            .try_acquire()
            .map_err(|_| MissionApiError::code(ErrorCode::RateLimited))?;
        let _slot = session
            .slots
            .try_acquire()
            .map_err(|_| MissionApiError::code(ErrorCode::RateLimited))?;
        request.extensions_mut().insert(session.clone());
        let mut revoked = session.revoked.clone();
        let deadline = std::cmp::min(session.expires_at, Instant::now() + REQUEST_TIMEOUT);
        tokio::select! {
            biased;
            _ = revoked.changed() => Err(MissionApiError::denied()),
            result = tokio::time::timeout_at(deadline.into(), next.run(request)) => {
                result.map_err(|_| if Instant::now() >= session.expires_at {
                    MissionApiError::denied()
                } else { MissionApiError::unavailable() })
            }
        }
    }
    .await;
    let mut response = result.unwrap_or_else(IntoResponse::into_response);
    if let Some(refusal) = response.extensions().get::<Refusal>() {
        eprintln!(
            "{}",
            serde_json::json!({
                "event":"swarm_http_refusal", "correlation_id":refusal.correlation,
                "code":refusal.code.as_str_name(), "method":method, "route":route,
                "role":role.map_or("UNAUTHENTICATED", |value| value.as_str_name())
            })
        );
    }
    mission_headers(&mut response);
    response
}
async fn mutation(
    State(state): State<MissionApiState>,
    Extension(session): Extension<Arc<Session>>,
    OriginalUri(uri): OriginalUri,
    request: Request,
) -> Result<Response, MissionApiError> {
    let mission =
        Uuid::from_slice(&state.0.scope.mission_id).map_err(|_| MissionApiError::invalid())?;
    let prefix = format!("/v0/swarm/missions/{mission}/");
    let operation = uri
        .path()
        .strip_prefix(&prefix)
        .ok_or_else(MissionApiError::denied)?;
    let role = match operation {
        "assignments:request" => ProcessRole::Supervisor,
        "skills:request" | "cooperative:consent" => ProcessRole::Worker,
        _ => return Err(MissionApiError::invalid()),
    };
    if session.role != role {
        return Err(MissionApiError::denied());
    }
    if uri.query().is_some()
        || one_header(request.headers(), "content-type") != Some("application/json")
    {
        return Err(MissionApiError::invalid());
    }
    let key = one_header(request.headers(), "idempotency-key")
        .filter(|key| valid_name(key))
        .ok_or_else(MissionApiError::invalid)?
        .to_owned();
    let bytes = to_bytes(request.into_body(), MAX_REQUEST_BYTES)
        .await
        .map_err(|_| MissionApiError::invalid())?;
    let intent: demo::WorkerIntent = codec::decode(&bytes)?;
    if intent.mission_id != state.0.scope.mission_id || intent.idempotency_key != key {
        return Err(MissionApiError::invalid());
    }
    let mut owner = state.0.owner.lock().await;
    owner.check_scope(&session.actor, &state.0.scope).await?;
    let receipt = match (&intent.operation, role, operation) {
        (
            Some(demo::worker_intent::Operation::Assignment(_)),
            ProcessRole::Supervisor,
            "assignments:request",
        ) => owner.assign(&session.actor, &intent).await?,
        (
            Some(demo::worker_intent::Operation::CooperativeConsent(_)),
            ProcessRole::Worker,
            "cooperative:consent",
        ) => owner.consent_cooperative(&session.actor, &intent).await?,
        (Some(demo::worker_intent::Operation::Skill(_)), ProcessRole::Worker, "skills:request") => {
            let started = Instant::now();
            let sample = tokio::time::timeout(Duration::from_secs(1), state.0.gateway.sample())
                .await
                .map_err(|_| MissionApiError::unavailable())??;
            let now = Instant::now();
            if sample.sampled_at < started
                || sample.sampled_at > now
                || now.duration_since(sample.sampled_at) > Duration::from_millis(250)
            {
                return Err(MissionApiError::unavailable());
            }
            owner
                .request_skill(&session.actor, &intent, &sample.session)
                .await?
        }
        _ => return Err(MissionApiError::invalid()),
    };
    Ok(json_response(
        StatusCode::ACCEPTED,
        codec::encode(&receipt, MAX_RESPONSE_BYTES)?,
    ))
}
fn token_hash(token: &str) -> blake3::Hash {
    blake3::Hash::from_bytes(blake3::derive_key(
        "engram.swarm.mission-session.v1",
        token.as_bytes(),
    ))
}
fn json_response(status: StatusCode, bytes: Vec<u8>) -> Response {
    (status, [("content-type", "application/json")], bytes).into_response()
}
fn mission_headers(response: &mut Response) {
    private_headers(response);
    response.headers_mut().insert(
        "vary",
        "Authorization, Origin, Host"
            .parse()
            .expect("constant header"),
    );
}
