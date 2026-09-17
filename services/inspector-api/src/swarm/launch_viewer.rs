//! Built same-origin viewer for one immutable presentation session.
//! The launcher retains this read-only credential; HTML and URLs never contain it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{OriginalUri, Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use rustix::fs::{openat, Dir, Mode, OFlags};

use super::{
    assets, one_header, session_guard, AssetLimits, PresentationConfig, PresentationError as Error,
    PresentationPublisher, PresentationState, SessionRevoker,
};

const INDEX_LIMIT: u64 = 256 * 1024;
const UI_ASSET_LIMIT: u64 = 8 * 1024 * 1024;
const UI_TOTAL_LIMIT: usize = 32 * 1024 * 1024;
const UI_ASSET_COUNT: usize = 64;
const HTML_CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; worker-src 'self' blob:; connect-src 'self' blob:; font-src 'self'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'none'";

#[derive(Clone)]
struct UiState {
    presentation: PresentationState,
    index: Bytes,
    assets: Arc<BTreeMap<String, (Bytes, &'static str)>>,
    cookie: HeaderValue,
    query: String,
}

/// Preload the built UI and verified imported scene for one loopback session.
/// Open `/?mission=<canonical mission UUID>` as a user-activated top-level
/// navigation. Only that navigation can establish the read-only `HttpOnly` cookie.
/// Retain the returned publisher and revoker; their existing lifetimes apply.
/// This router can be merged with the separately authenticated mission router.
///
/// # Errors
/// Rejects invalid presentation configuration, missing/unsafe/bounded UI files,
/// or unavailable/hash-mismatched imported assets. No runtime file reads occur.
pub fn open(
    config: PresentationConfig,
    imported_scene_root: &Path,
    built_ui_root: &Path,
) -> Result<(Router, PresentationPublisher, SessionRevoker), Error> {
    let cookie = HeaderValue::from_str(&format!(
        "engram_swarm_presentation={}",
        config.session_token
    ))
    .map_err(|_| Error::InvalidArgument)?;
    let (presentation, publisher, revoker) = PresentationState::open(
        config,
        imported_scene_root,
        AssetLimits {
            max_asset_bytes: 128 * 1024 * 1024,
            max_total_bytes: 256 * 1024 * 1024,
        },
    )?;
    let query = format!(
        "mission={}",
        uuid::Uuid::from_slice(&presentation.binding.scope.mission_id)
            .map_err(|_| Error::InvalidArgument)?
    );
    let root = assets::root_directory(built_ui_root)?;
    let index = assets::read_file(&root, "index.html", INDEX_LIMIT)?;
    if index.is_empty() {
        return Err(Error::EvidenceUnavailable);
    }
    let ui = UiState {
        presentation: presentation.clone(),
        index,
        assets: Arc::new(load_assets(&root)?),
        cookie,
        query,
    };
    let page = Router::new()
        .route("/", get(index_route))
        .layer(middleware::from_fn_with_state(ui.clone(), navigation_guard))
        .with_state(ui.clone());
    let files = Router::new()
        .route("/assets/{*path}", get(ui_asset))
        .layer(middleware::from_fn_with_state(
            presentation.clone(),
            session_guard,
        ))
        .with_state(ui);
    Ok((
        page.merge(files)
            .merge(super::router(presentation).reset_fallback()),
        publisher,
        revoker,
    ))
}

fn load_assets(
    root: &rustix::fd::OwnedFd,
) -> Result<BTreeMap<String, (Bytes, &'static str)>, Error> {
    let directory = openat(
        root,
        "assets",
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| Error::EvidenceUnavailable)?;
    let mut entries = Dir::read_from(&directory).map_err(|_| Error::EvidenceUnavailable)?;
    let mut files = BTreeMap::new();
    let mut total = 0;
    while let Some(entry) = entries.read() {
        let entry = entry.map_err(|_| Error::EvidenceUnavailable)?;
        let name = entry
            .file_name()
            .to_str()
            .map_err(|_| Error::InvalidArgument)?;
        if matches!(name, "." | "..") {
            continue;
        }
        if files.len() >= UI_ASSET_COUNT || !assets::safe_relative_path(name) {
            return Err(Error::InvalidArgument);
        }
        let mime = match Path::new(name).extension().and_then(|v| v.to_str()) {
            Some("js") => "text/javascript; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("wasm") => "application/wasm",
            _ => return Err(Error::InvalidArgument),
        };
        let bytes = assets::read_file(&directory, name, UI_ASSET_LIMIT)?;
        total += bytes.len();
        if total > UI_TOTAL_LIMIT {
            return Err(Error::InvalidArgument);
        }
        files.insert(name.into(), (bytes, mime));
    }
    if files.is_empty() {
        return Err(Error::EvidenceUnavailable);
    }
    Ok(files)
}

async fn navigation_guard(State(ui): State<UiState>, mut request: Request, next: Next) -> Response {
    let headers = request.headers();
    if request.uri().query() != Some(&ui.query)
        || !matches!(
            one_header(headers, "sec-fetch-site"),
            Some("none" | "same-origin")
        )
        || one_header(headers, "sec-fetch-mode") != Some("navigate")
        || one_header(headers, "sec-fetch-dest") != Some("document")
        || one_header(headers, "sec-fetch-user") != Some("?1")
    {
        return Error::ScopeDenied.into_response();
    }
    // Only an explicit user navigation may receive the launcher's presentation
    // cookie. The shared guard still checks its hash, lifetime, revocation,
    // literal Host/Origin, method/framing, and forbidden authority headers.
    request.headers_mut().insert("cookie", ui.cookie.clone());
    request
        .headers_mut()
        .insert("sec-fetch-site", HeaderValue::from_static("same-origin"));
    let mut response = session_guard(State(ui.presentation.clone()), request, next).await;
    if response.status() == StatusCode::OK {
        let seconds = ui
            .presentation
            .binding
            .expires_at
            .saturating_duration_since(Instant::now())
            .as_secs();
        if seconds == 0 {
            return Error::ScopeDenied.into_response();
        }
        let cookie = format!(
            "{}; HttpOnly; SameSite=Strict; Path=/; Max-Age={seconds}",
            ui.cookie.to_str().expect("validated cookie")
        );
        response
            .headers_mut()
            .insert("set-cookie", cookie.parse().expect("validated cookie"));
        response.headers_mut().insert(
            "content-security-policy",
            HeaderValue::from_static(HTML_CSP),
        );
        response.headers_mut().insert("vary", HeaderValue::from_static(
            "Cookie, Origin, Host, Sec-Fetch-Site, Sec-Fetch-Mode, Sec-Fetch-Dest, Sec-Fetch-User"));
    }
    response
}

async fn index_route(State(ui): State<UiState>) -> impl IntoResponse {
    ([("content-type", "text/html; charset=utf-8")], ui.index)
}

async fn ui_asset(
    State(ui): State<UiState>,
    OriginalUri(uri): OriginalUri,
) -> Result<Response, Error> {
    let path = uri
        .path()
        .strip_prefix("/assets/")
        .ok_or(Error::InvalidArgument)?;
    if uri.query().is_some() || path.contains('/') || !assets::safe_relative_path(path) {
        return Err(Error::InvalidArgument);
    }
    let (bytes, mime) = ui.assets.get(path).ok_or(Error::EvidenceUnavailable)?;
    Ok(([("content-type", *mime)], bytes.clone()).into_response())
}
