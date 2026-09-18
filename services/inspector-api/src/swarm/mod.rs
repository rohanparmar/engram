//! Opt-in, read-only presentation transport. No browser or model write API.

mod assets;
pub mod authored_g1;
pub mod bootstrap;
pub mod driver;
pub mod gateway;
pub mod launch;
pub mod launch_viewer;
pub mod mission;
mod stream;
mod presentation_workers;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{OriginalUri, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::Engine as _;
use engram_core::demo::{ErrorCode, Scope};
use tokio::sync::{watch, Semaphore};

/// Trusted launcher configuration; never deserialized from a request.
/// The launcher supplies a fresh 256-bit random token encoded as lowercase hex.
/// Body names must come from the exact compiled native model, not browser input.
pub struct PresentationConfig {
    pub origin: String,
    pub scope: Scope,
    pub scene_sha256: [u8; 32],
    pub configuration_sha256: [u8; 32],
    pub body_names: BTreeSet<String>,
    /// Exact initialized robot IDs and names; an empty map supports legacy frames.
    pub robots: BTreeMap<Vec<u8>, String>,
    pub session_token: String,
    pub session_expires_at: Instant,
}

/// Bounded immutable bytes loaded from an already accepted imported package.
#[derive(Clone, Copy)]
pub struct AssetLimits {
    pub max_asset_bytes: u64,
    pub max_total_bytes: u64,
}

/// Stable, value-free failures. No paths, raw input, credentials or debug text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresentationError {
    InvalidArgument,
    ScopeDenied,
    StaleRevision,
    EvidenceUnavailable,
    DependencyFailed,
    ResourceBusy,
}

impl std::fmt::Display for PresentationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidArgument => "INVALID_ARGUMENT",
            Self::ScopeDenied => "SCOPE_DENIED",
            Self::StaleRevision => "STALE_REVISION",
            Self::EvidenceUnavailable => "EVIDENCE_UNAVAILABLE",
            Self::DependencyFailed => "DEPENDENCY_FAILED",
            Self::ResourceBusy => "RESOURCE_BUSY",
        })
    }
}

impl std::error::Error for PresentationError {}

impl IntoResponse for PresentationError {
    fn into_response(self) -> Response {
        let (status, code, retryable) = match self {
            Self::InvalidArgument => (StatusCode::BAD_REQUEST, ErrorCode::InvalidArgument, false),
            Self::ScopeDenied => (StatusCode::FORBIDDEN, ErrorCode::ScopeDenied, false),
            Self::StaleRevision => (StatusCode::CONFLICT, ErrorCode::StaleRevision, false),
            Self::EvidenceUnavailable => {
                (StatusCode::NOT_FOUND, ErrorCode::EvidenceUnavailable, false)
            }
            Self::DependencyFailed => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::DependencyFailed,
                true,
            ),
            Self::ResourceBusy => (StatusCode::TOO_MANY_REQUESTS, ErrorCode::ResourceBusy, true),
        };
        let mut response = (status, Json(serde_json::json!({
            "code": code.as_str_name(), "retryable": retryable,
            "correlationId": base64::engine::general_purpose::STANDARD.encode(uuid::Uuid::now_v7().as_bytes()),
            "reason": code.as_str_name(),
        }))).into_response();
        private_headers(&mut response);
        response
    }
}

struct Binding {
    origin: String,
    host: String,
    scope: Scope,
    scene_sha256: [u8; 32],
    configuration_sha256: [u8; 32],
    source_kind: i32,
    body_names: BTreeSet<String>,
    robots: BTreeMap<Vec<u8>, String>,
    session_hash: blake3::Hash,
    expires_at: Instant,
}

/// One fixed mission/run presentation session. Contains no raw session token.
#[derive(Clone)]
pub struct PresentationState {
    binding: Arc<Binding>,
    frames: watch::Receiver<Option<Arc<stream::Published>>>,
    revoked: watch::Receiver<bool>,
    assets: Arc<assets::AssetStore>,
    stream_slots: Arc<Semaphore>,
}

/// In-process publication capability, held only by the trusted native observer.
#[derive(Clone)]
pub struct PresentationPublisher {
    binding: Arc<Binding>,
    frames: Arc<Mutex<watch::Sender<Option<Arc<stream::Published>>>>>,
}

/// Trusted launcher revocation handle. Never exposed over HTTP.
#[derive(Clone)]
pub struct SessionRevoker {
    revoked: watch::Sender<bool>,
}

impl SessionRevoker {
    pub fn revoke(&self) {
        self.revoked.send_replace(true);
    }
}

impl PresentationState {
    /// Install a separate Presentation-kind session and exact imported scene.
    /// The dedicated listener must bind the same literal-loopback origin.
    /// Dropping the publisher closes its stream; dropping the revoker closes
    /// the session. A replacement publisher requires a fresh session/bootstrap.
    ///
    /// # Errors
    /// Rejects invalid fixed identities, token/origin/expiry or scene setup.
    pub fn open(
        config: PresentationConfig,
        imported_scene_root: &Path,
        limits: AssetLimits,
    ) -> Result<(Self, PresentationPublisher, SessionRevoker), PresentationError> {
        let host = config
            .origin
            .strip_prefix("http://")
            .ok_or(PresentationError::InvalidArgument)?;
        let address: SocketAddr = host
            .parse()
            .map_err(|_| PresentationError::InvalidArgument)?;
        let lifetime = config
            .session_expires_at
            .checked_duration_since(Instant::now());
        if !address.ip().is_loopback()
            || address.port() == 0
            || address.to_string() != host
            || !hex_digest(&config.session_token)
            || !imported_scene_root.is_absolute()
            || limits.max_asset_bytes == 0
            || limits.max_total_bytes < limits.max_asset_bytes
            || lifetime
                .is_none_or(|lifetime| lifetime.is_zero() || lifetime > Duration::from_mins(30))
            || !valid_scope(&config.scope)
            || config.body_names.is_empty()
            || config.body_names.len() > 512
            || config.body_names.iter().any(|name| !valid_name(name))
            || config.robots.len() > 7
            || config.robots.iter().any(|(id, name)| {
                !presentation_workers::valid_id(id)
                    || !valid_name(name)
                    || !config.body_names.contains(&format!("{name}.base"))
            })
            || config.robots.values().collect::<BTreeSet<_>>().len() != config.robots.len()
        {
            return Err(PresentationError::InvalidArgument);
        }
        let assets = Arc::new(assets::AssetStore::open(
            imported_scene_root,
            config.scene_sha256,
            limits,
        )?);
        let binding = Arc::new(Binding {
            host: host.into(),
            origin: config.origin,
            scope: config.scope,
            scene_sha256: config.scene_sha256,
            configuration_sha256: config.configuration_sha256,
            body_names: config.body_names,
            robots: config.robots,
            source_kind: assets.source_kind,
            session_hash: token_hash(&config.session_token),
            expires_at: config.session_expires_at,
        });
        let (frames, receive_frames) = watch::channel(None);
        let (revoked, receive_revoked) = watch::channel(false);
        Ok((
            Self {
                binding: binding.clone(),
                frames: receive_frames,
                revoked: receive_revoked,
                assets,
                stream_slots: Arc::new(Semaphore::new(8)),
            },
            PresentationPublisher {
                binding,
                frames: Arc::new(Mutex::new(frames)),
            },
            SessionRevoker { revoked },
        ))
    }

    fn authorize(&self, headers: &HeaderMap) -> Result<(), PresentationError> {
        let denied = PresentationError::ScopeDenied;
        if Instant::now() >= self.binding.expires_at
            || *self.revoked.borrow()
            || self.revoked.has_changed().is_err()
            || headers.contains_key("authorization")
            || headers
                .keys()
                .any(|name| name.as_str().starts_with("x-engram-"))
            || one_header(headers, "host") != Some(self.binding.host.as_str())
            || headers.contains_key("origin")
                && one_header(headers, "origin") != Some(self.binding.origin.as_str())
            || headers.contains_key("sec-fetch-site")
                && one_header(headers, "sec-fetch-site") != Some("same-origin")
        {
            return Err(denied);
        }
        let cookies = one_header(headers, "cookie").ok_or(denied)?;
        if cookies.len() > 4096 {
            return Err(denied);
        }
        let mut credential = None;
        for cookie in cookies.split(';') {
            let (name, value) = cookie.trim().split_once('=').ok_or(denied)?;
            if name == "engram_swarm_presentation" && credential.replace(value).is_some() {
                return Err(denied);
            }
        }
        let token = credential.filter(|value| hex_digest(value)).ok_or(denied)?;
        if token_hash(token) != self.binding.session_hash {
            return Err(denied);
        }
        Ok(())
    }
}

/// Dedicated read-only router; never wrap it with the legacy wildcard CORS layer.
pub fn router(state: PresentationState) -> Router {
    Router::new()
        .route("/v0/swarm/missions/{id}/stream", get(stream_route))
        .route("/v0/swarm/assets/{sha}/{*path}", get(asset_route))
        .fallback(|| async { PresentationError::EvidenceUnavailable })
        .layer(middleware::from_fn_with_state(state.clone(), session_guard))
        .with_state(state)
}

async fn session_guard(
    State(state): State<PresentationState>,
    request: Request,
    next: Next,
) -> Response {
    let error = state.authorize(request.headers()).err().or_else(|| {
        (request.method() != Method::GET
            || request.uri().scheme().is_some()
            || request.uri().authority().is_some()
            || request.headers().contains_key("transfer-encoding")
            || request.headers().contains_key("range")
            || request.headers().contains_key("content-length")
                && one_header(request.headers(), "content-length") != Some("0"))
        .then_some(PresentationError::InvalidArgument)
    });
    let mut response = if let Some(error) = error {
        error.into_response()
    } else {
        next.run(request).await
    };
    private_headers(&mut response);
    response
}

async fn asset_route(
    State(state): State<PresentationState>,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, PresentationError> {
    let mut hash = String::with_capacity(64);
    for byte in state.binding.scene_sha256 {
        write!(&mut hash, "{byte:02x}").expect("writing to a string cannot fail");
    }
    let prefix = format!("/v0/swarm/assets/{hash}/");
    let path = uri
        .path()
        .strip_prefix(&prefix)
        .filter(|path| assets::safe_relative_path(path))
        .ok_or(PresentationError::EvidenceUnavailable)?;
    if uri.query().is_some() {
        return Err(PresentationError::InvalidArgument);
    }
    let asset = state
        .assets
        .entries
        .get(path)
        .ok_or(PresentationError::EvidenceUnavailable)?;
    let mut response = asset.bytes.clone().into_response();
    response
        .headers_mut()
        .insert("content-type", asset.mime.parse().expect("constant MIME"));
    response.headers_mut().insert(
        "etag",
        format!("\"{}\"", asset.sha256)
            .parse()
            .expect("validated digest"),
    );
    private_headers(&mut response);
    Ok(response)
}

async fn stream_route(
    State(state): State<PresentationState>,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, PresentationError> {
    let mission = uuid::Uuid::from_slice(&state.binding.scope.mission_id)
        .map_err(|_| PresentationError::InvalidArgument)?;
    if uri.path() != format!("/v0/swarm/missions/{mission}/stream") || uri.query().is_some() {
        return Err(PresentationError::ScopeDenied);
    }
    if state.frames.borrow().is_none() || state.frames.has_changed().is_err() {
        return Err(PresentationError::DependencyFailed);
    }
    let slot = state
        .stream_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| PresentationError::ResourceBusy)?;
    let mut response = stream::response(
        state.frames.clone(),
        state.revoked.clone(),
        state.binding.expires_at,
        slot,
    );
    private_headers(&mut response);
    Ok(response)
}

fn private_headers(response: &mut Response) {
    for (name, value) in [
        ("cache-control", "no-store"),
        ("vary", "Cookie, Origin, Host"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "same-origin"),
        ("referrer-policy", "no-referrer"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'; sandbox",
        ),
    ] {
        response
            .headers_mut()
            .insert(name, value.parse().expect("constant header"));
    }
}

fn one_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        None
    } else {
        Some(value)
    }
}
fn token_hash(value: &str) -> blake3::Hash {
    blake3::Hash::from_bytes(blake3::derive_key(
        "engram.swarm.presentation-session.v1",
        value.as_bytes(),
    ))
}
fn hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_.:-".contains(&byte))
}
fn valid_scope(scope: &Scope) -> bool {
    [
        &scope.tenant_id,
        &scope.site_id,
        &scope.mission_id,
        &scope.run_id,
    ]
    .into_iter()
    .all(|id| id.len() == 16 && id[6] >> 4 == 7 && id[8] >> 6 == 2)
        && valid_name(&scope.purpose)
}
