//! Current, dual-capability source-only evidence reads from the configured owner.
use super::{
    header, header_secret, import_failure, one_header, to_bytes, Arc, CapabilityKind, Duration,
    Extension, HeaderValue, ImportFailure, IntoResponse, Mutex, NativeHttpOwner, Request, Response,
    State, StatusCode, Store,
};
use crate::homewalk::admission::{NativeEvidenceReadError, NativeEvidenceSelection};

mod representation;

const CONTRACT: &str = "engram.homewalk-source-evidence/v1";
const PERSONAL_CONTRACT: &str = "engram.homewalk-source-evidence/v2";
const PERSONAL_BOUNDED_CONTRACT: &str = "engram.homewalk-source-evidence/v3";

pub(super) async fn metadata(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    respond(&store, &native, request, false).await
}

pub(super) async fn mcap(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    respond(&store, &native, request, true).await
}

async fn respond(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
    raw: bool,
) -> Response {
    let result = tokio::time::timeout(
        Duration::from_secs(30),
        consume(store, native, request, raw),
    )
    .await
    .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into()));
    let mut response = result.unwrap_or_else(import_failure);
    response.headers_mut().insert(
        header::VARY,
        HeaderValue::from_static("X-Engram-Memory-Capability, X-Engram-Evidence-Capability"),
    );
    response
}

async fn consume(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
    raw: bool,
) -> Result<Response, ImportFailure> {
    let memory = header_secret(request.headers(), CapabilityKind::MemoryRead)?;
    let evidence = header_secret(request.headers(), CapabilityKind::EvidenceRead)?;
    store
        .lock()
        .await
        .authorize_source_evidence(&memory, &evidence)
        .await?;
    if request.uri().query().is_some() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    if request.headers().contains_key(header::CONTENT_ENCODING) {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE.into());
    }
    let (route, contract) = {
        let native = native.lock().await;
        let route = native.source_route();
        let contract = if native.owner.bounded_source_index_limits().is_some() {
            PERSONAL_BOUNDED_CONTRACT
        } else if matches!(route, super::ImportRoute::PersonalSource) {
            PERSONAL_CONTRACT
        } else {
            CONTRACT
        };
        (route, contract)
    };
    match one_header(request.headers(), "x-engram-homewalk-contract") {
        Some(value) if value == contract => (),
        Some(_) => return Err(ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let selection = selection(request.uri().path(), raw, route.prefix())?;
    let body = tokio::time::timeout(Duration::from_secs(2), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let read = store
        .read_source_import_evidence(&memory, &evidence, selection, &mut native.owner)
        .await
        .map_err(|error| match error {
            NativeEvidenceReadError::Admission(error) => ImportFailure::from(error),
            NativeEvidenceReadError::ResourceLimit => StatusCode::PAYLOAD_TOO_LARGE.into(),
        })?;
    // Both representations repeat the owner read. Correlation is immutable
    // identity, not cached permission or an evidence URL carrying a grant.
    let request_hash = representation::hex(read.source().request_sha256());
    let receipt_hash = representation::hex(read.receipt_sha256());
    let projection_hash = representation::hex(read.projection().byte_integrity_sha256.as_bytes());
    let (content_type, bytes) = if raw {
        ("application/mcap", read.into_mcap_bytes())
    } else {
        ("application/json", representation::encode(&read, contract)?)
    };
    Ok((
        [
            ("content-type", content_type),
            ("x-engram-homewalk-contract", contract),
            (
                "x-engram-source-import-request-sha256",
                request_hash.as_str(),
            ),
            (
                "x-engram-source-import-receipt-sha256",
                receipt_hash.as_str(),
            ),
            ("x-engram-projection-sha256", projection_hash.as_str()),
        ],
        bytes,
    )
        .into_response())
}

fn selection(path: &str, raw: bool, prefix: &str) -> Result<NativeEvidenceSelection, StatusCode> {
    let path = if raw {
        path.strip_suffix("/mcap").ok_or(StatusCode::BAD_REQUEST)?
    } else {
        path
    };
    let mut parts = path
        .strip_prefix(prefix)
        .ok_or(StatusCode::BAD_REQUEST)?
        .split('/');
    let import = super::human_claim::uuid(parts.next().ok_or(StatusCode::BAD_REQUEST)?)?;
    if parts.next() != Some("evidence") {
        return Err(StatusCode::BAD_REQUEST);
    }
    let event = super::human_claim::uuid(parts.next().ok_or(StatusCode::BAD_REQUEST)?)?;
    let text = parts.next().ok_or(StatusCode::BAD_REQUEST)?;
    let ordinal = text.parse::<u8>().map_err(|_| StatusCode::BAD_REQUEST)?;
    if ordinal.to_string() != text || parts.next().is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    NativeEvidenceSelection::new(import, event, ordinal).map_err(super::status)
}
