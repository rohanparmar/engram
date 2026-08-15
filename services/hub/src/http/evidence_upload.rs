//! Capability-gated, local-development-only Evidence upload endpoint.
//!
//! The HTTP adapter verifies one exact ticket-bound MCAP, persists its bytes
//! beneath an already-opened local root, and only then records an upload
//! observation. That observation is distinct from the later sync durability
//! acknowledgement and never grants Edge reclamation authority.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Component, Path};
use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::put;
use axum::{Json, Router};
use engram_mcap_adapter::{index_bytes, AdapterByteSha256, IndexLimits};
use rustix::fs::{fsync, open, openat, renameat, Mode, OFlags};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant};

use crate::sync::evidence::{
    local_upload_capability_sha256, EvidenceObjectVersion, EvidenceUploadStoreError,
    PostgresEvidenceUploadStore, VerifiedEvidenceUpload,
};
use crate::sync::postgres::LocalSyncScope;

const CAPABILITY_HEADER: &str = "x-engram-evidence-upload-capability";
const OBJECT_VERSION_HEADER: &str = "x-engram-evidence-object-version";
const ROOT_ID: &str = "hub-evidence";

/// Stable startup failures for the local upload adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceUploadHttpConfigurationError {
    InvalidRoot,
    InvalidLimits,
}

impl Display for EvidenceUploadHttpConfigurationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRoot => "local Evidence upload root is invalid",
            Self::InvalidLimits => "local Evidence upload limits are invalid",
        })
    }
}

impl Error for EvidenceUploadHttpConfigurationError {}

struct UploadRoot(rustix::fd::OwnedFd);

#[derive(Clone)]
struct EvidenceUploadHttpState {
    database_url: String,
    scope: LocalSyncScope,
    root: Arc<UploadRoot>,
    limits: IndexLimits,
}

/// Builds the local ticket-bound `PUT` router from an existing absolute root.
///
/// # Errors
///
/// Rejects a missing, relative, symlinked, or non-directory root and a zero
/// file budget before serving any request.
pub fn router(
    database_url: impl Into<String>,
    scope: LocalSyncScope,
    root: &Path,
    limits: IndexLimits,
) -> Result<Router, EvidenceUploadHttpConfigurationError> {
    if !root.is_absolute() || limits.max_file_bytes == 0 {
        return Err(EvidenceUploadHttpConfigurationError::InvalidLimits);
    }
    let descriptor = open(
        root,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
        Mode::empty(),
    )
    .map_err(|_| EvidenceUploadHttpConfigurationError::InvalidRoot)?;
    Ok(Router::new()
        .route(
            "/v1/sync/evidence-uploads/{ticket_id}",
            put(upload_evidence),
        )
        .with_state(EvidenceUploadHttpState {
            database_url: database_url.into(),
            scope,
            root: Arc::new(UploadRoot(descriptor)),
            limits,
        }))
}

async fn upload_evidence(
    State(state): State<EvidenceUploadHttpState>,
    AxumPath(ticket_id): AxumPath<String>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, EvidenceUploadHttpError> {
    let ticket_id = parse_uuid_v7(&ticket_id)?;
    let token_sha256 = capability_digest(&headers)?;
    let mut store =
        PostgresEvidenceUploadStore::open_local_candidate(&state.database_url, state.scope.clone())
            .await
            .map_err(EvidenceUploadHttpError::from_store)?;
    let authorized = store
        .authorize_upload(ticket_id, token_sha256)
        .await
        .map_err(EvidenceUploadHttpError::from_store)?;
    if authorized.placement.root_id() != ROOT_ID
        || authorized.maximum_bytes > state.limits.max_file_bytes
    {
        return Err(EvidenceUploadHttpError::internal());
    }
    validate_content_length(&headers, authorized.maximum_bytes)?;
    let limit = usize::try_from(authorized.maximum_bytes)
        .ok()
        .and_then(|value| value.checked_add(1))
        .ok_or_else(EvidenceUploadHttpError::resource_limit)?;
    let bytes = to_bytes(body, limit)
        .await
        .map_err(|_| EvidenceUploadHttpError::resource_limit())?;
    let uploaded_bytes =
        u64::try_from(bytes.len()).map_err(|_| EvidenceUploadHttpError::resource_limit())?;
    if uploaded_bytes != authorized.maximum_bytes {
        return Err(EvidenceUploadHttpError::invalid());
    }
    index_bytes(
        &bytes,
        Some(AdapterByteSha256::from_bytes(authorized.evidence_sha256)),
        &state.limits,
    )
    .map_err(|_| EvidenceUploadHttpError::invalid())?;
    let object_version_text = hex_digest(authorized.evidence_sha256);
    let object_version = EvidenceObjectVersion::try_new(&object_version_text)
        .map_err(EvidenceUploadHttpError::from_store)?;
    let final_name = exact_file_name(authorized.placement.relative_path())?;
    let root = Arc::clone(&state.root);
    let persisted_bytes = bytes.to_vec();
    let persisted_digest = authorized.evidence_sha256;
    tokio::task::spawn_blocking(move || {
        persist_exact(&root.0, &final_name, &persisted_bytes, persisted_digest)
    })
    .await
    .map_err(|_| EvidenceUploadHttpError::unavailable())?
    .map_err(|_| EvidenceUploadHttpError::unavailable())?;
    store
        .record_verified_upload(&VerifiedEvidenceUpload {
            ticket_id: authorized.ticket_id,
            token_sha256,
            evidence_id: authorized.evidence_id,
            evidence_sha256: authorized.evidence_sha256,
            uploaded_bytes,
            object_version,
        })
        .await
        .map_err(EvidenceUploadHttpError::from_store)?;

    let mut response = StatusCode::CREATED.into_response();
    response.headers_mut().insert(
        HeaderName::from_static(OBJECT_VERSION_HEADER),
        HeaderValue::from_str(&object_version_text)
            .map_err(|_| EvidenceUploadHttpError::internal())?,
    );
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

fn capability_digest(headers: &HeaderMap) -> Result<[u8; 32], EvidenceUploadHttpError> {
    let mut values = headers.get_all(CAPABILITY_HEADER).iter();
    let value = values
        .next()
        .and_then(|value| value.to_str().ok())
        .filter(|_| values.next().is_none())
        .ok_or_else(EvidenceUploadHttpError::denied)?;
    local_upload_capability_sha256(value).map_err(|_| EvidenceUploadHttpError::denied())
}

fn validate_content_length(
    headers: &HeaderMap,
    expected: u64,
) -> Result<(), EvidenceUploadHttpError> {
    let mut values = headers.get_all(axum::http::header::CONTENT_LENGTH).iter();
    let Some(value) = values.next() else {
        return Err(EvidenceUploadHttpError::invalid());
    };
    if values.next().is_some()
        || value
            .to_str()
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            != Some(expected)
    {
        return Err(EvidenceUploadHttpError::invalid());
    }
    Ok(())
}

fn exact_file_name(relative_path: &str) -> Result<String, EvidenceUploadHttpError> {
    let mut components = Path::new(relative_path).components();
    let Some(Component::Normal(name)) = components.next() else {
        return Err(EvidenceUploadHttpError::internal());
    };
    if components.next().is_some() {
        return Err(EvidenceUploadHttpError::internal());
    }
    name.to_str()
        .map(str::to_owned)
        .ok_or_else(EvidenceUploadHttpError::internal)
}

fn persist_exact(
    root: &rustix::fd::OwnedFd,
    final_name: &str,
    bytes: &[u8],
    expected_sha256: [u8; 32],
) -> Result<(), std::io::Error> {
    persist_exact_with_root_sync(root, final_name, bytes, expected_sha256, |root| {
        fsync(root).map_err(Into::into)
    })
}

fn persist_exact_with_root_sync(
    root: &rustix::fd::OwnedFd,
    final_name: &str,
    bytes: &[u8],
    expected_sha256: [u8; 32],
    sync_root: impl FnOnce(&rustix::fd::OwnedFd) -> Result<(), std::io::Error>,
) -> Result<(), std::io::Error> {
    if existing_file_matches(root, final_name, bytes.len(), expected_sha256)? {
        return sync_root(root);
    }
    let temporary_name = format!(".{}.{}.upload", final_name, Uuid::now_v7());
    let descriptor = openat(
        root,
        &temporary_name,
        OFlags::WRONLY | OFlags::CLOEXEC | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW,
        Mode::RUSR | Mode::WUSR,
    )?;
    let mut file = File::from(descriptor);
    file.write_all(bytes)?;
    file.sync_all()?;
    renameat(root, &temporary_name, root, final_name)?;
    sync_root(root)
}

fn existing_file_matches(
    root: &rustix::fd::OwnedFd,
    final_name: &str,
    expected_bytes: usize,
    expected_sha256: [u8; 32],
) -> Result<bool, std::io::Error> {
    let descriptor = match openat(
        root,
        final_name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(descriptor) => descriptor,
        Err(error) if error == rustix::io::Errno::NOENT => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let mut file = File::from(descriptor);
    let metadata = file.metadata()?;
    if !metadata.is_file() || usize::try_from(metadata.len()).ok() != Some(expected_bytes) {
        return Err(std::io::Error::other("existing Evidence object conflicts"));
    }
    let mut stored = Vec::with_capacity(expected_bytes);
    file.read_to_end(&mut stored)?;
    let actual: [u8; 32] = Sha256::digest(&stored).into();
    if actual != expected_sha256 {
        return Err(std::io::Error::other("existing Evidence object conflicts"));
    }
    Ok(true)
}

fn parse_uuid_v7(value: &str) -> Result<Uuid, EvidenceUploadHttpError> {
    let value = Uuid::parse_str(value).map_err(|_| EvidenceUploadHttpError::invalid())?;
    if value.get_version_num() == 7 && value.get_variant() == Variant::RFC4122 {
        Ok(value)
    } else {
        Err(EvidenceUploadHttpError::invalid())
    }
}

fn hex_digest(value: [u8; 32]) -> String {
    use std::fmt::Write as _;

    value
        .iter()
        .fold(String::with_capacity(64), |mut out, byte| {
            write!(&mut out, "{byte:02x}").expect("writing to a String cannot fail");
            out
        })
}

#[derive(Serialize)]
struct ErrorEnvelope {
    error: ErrorBody,
}

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: &'static str,
    retryable: bool,
}

struct EvidenceUploadHttpError {
    status: StatusCode,
    body: ErrorBody,
}

impl EvidenceUploadHttpError {
    const fn denied() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "ENGRAM_EVIDENCE_UPLOAD_DENIED",
            "Evidence upload was denied",
            false,
        )
    }

    const fn invalid() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "ENGRAM_INVALID_ARGUMENT",
            "Evidence upload request is invalid",
            false,
        )
    }

    const fn resource_limit() -> Self {
        Self::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "ENGRAM_RESOURCE_LIMIT",
            "Evidence upload exceeds its ticket limit",
            false,
        )
    }

    const fn unavailable() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "ENGRAM_RETRYABLE",
            "Evidence upload storage is temporarily unavailable",
            true,
        )
    }

    const fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ENGRAM_INTERNAL",
            "Evidence upload state is invalid",
            false,
        )
    }

    const fn new(
        status: StatusCode,
        code: &'static str,
        message: &'static str,
        retryable: bool,
    ) -> Self {
        Self {
            status,
            body: ErrorBody {
                code,
                message,
                retryable,
            },
        }
    }

    const fn from_store(error: EvidenceUploadStoreError) -> Self {
        match error {
            EvidenceUploadStoreError::TicketUnavailable
            | EvidenceUploadStoreError::TicketExpired => Self::denied(),
            EvidenceUploadStoreError::InvalidRequest
            | EvidenceUploadStoreError::ParentUnavailable
            | EvidenceUploadStoreError::IdempotencyConflict => Self::invalid(),
            EvidenceUploadStoreError::Database => Self::unavailable(),
            EvidenceUploadStoreError::SessionNotCurrent
            | EvidenceUploadStoreError::SessionSuperseded
            | EvidenceUploadStoreError::UploadNotVerified
            | EvidenceUploadStoreError::InvalidStoredState => Self::internal(),
        }
    }
}

impl IntoResponse for EvidenceUploadHttpError {
    fn into_response(self) -> Response {
        let mut response = (self.status, Json(ErrorEnvelope { error: self.body })).into_response();
        response.headers_mut().insert(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        );
        response
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TempDirectory(std::path::PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "engram-evidence-upload-http-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&path).expect("unique temporary directory is created");
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn exact_existing_file_must_reestablish_root_durability() {
        let directory = TempDirectory::new();
        let bytes = b"already persisted Evidence";
        std::fs::write(directory.0.join("evidence.mcap"), bytes).expect("fixture file is written");
        let root = open(
            &directory.0,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .expect("fixture root opens");
        let expected_sha256: [u8; 32] = Sha256::digest(bytes).into();

        let error =
            persist_exact_with_root_sync(&root, "evidence.mcap", bytes, expected_sha256, |_| {
                Err(std::io::Error::other("injected root fsync failure"))
            })
            .expect_err("an exact existing file cannot bypass root fsync");

        assert_eq!(error.kind(), std::io::ErrorKind::Other);
    }
}
