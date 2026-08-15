//! Reconnecting Edge synchronization with explicit local or workload-mTLS transport.
//!
//! Event synchronization remains higher priority than the bounded local-only
//! MCAP Evidence lane. Update packages, remote backpressure, production
//! acknowledgement authority, and Evidence reclaim remain fail closed.

use std::fmt::{Debug, Display, Formatter};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use axum::http::Uri;
use engram_core::artifact::canonicalize_artifact_versions;
use engram_core::proto::ArtifactVersion;
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant};

mod client;
pub mod protocol;
pub mod store;

pub(crate) use client::run_reconnecting_local_event_sync;
pub use client::{synchronize_local_events_until_idle, LocalSyncError, LocalSyncRunSummary};

use protocol::LocalSyncScope;

/// In-process observation of the latest validated Hub artifact snapshot.
///
/// This state is comparison-only: it is neither durable installed state nor
/// authority to download, stage, or activate an artifact.
#[derive(Clone, Debug, Default)]
pub(crate) struct ArtifactHintState {
    inner: Arc<Mutex<ArtifactHintStateInner>>,
}

#[derive(Debug, Default)]
struct ArtifactHintStateInner {
    generation: u64,
    snapshot: Option<Arc<[ArtifactVersion]>>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ArtifactHintObservation {
    pub(crate) observed: bool,
    pub(crate) generation: u64,
    pub(crate) count: usize,
}

impl ArtifactHintState {
    pub(crate) fn observe(&self, snapshot: &[ArtifactVersion]) {
        let mut inner = self.lock();
        inner.generation = inner.generation.saturating_add(1);
        inner.snapshot = Some(Arc::from(snapshot));
    }

    pub(crate) fn observation(&self) -> ArtifactHintObservation {
        let inner = self.lock();
        ArtifactHintObservation {
            observed: inner.snapshot.is_some(),
            generation: inner.generation,
            count: inner.snapshot.as_ref().map_or(0, |snapshot| snapshot.len()),
        }
    }

    #[cfg(test)]
    pub(crate) fn latest(&self) -> Option<Arc<[ArtifactVersion]>> {
        Some(Arc::clone(self.lock().snapshot.as_ref()?))
    }

    fn lock(&self) -> MutexGuard<'_, ArtifactHintStateInner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Explicit peer, Scope, and optional workload-mTLS transport configuration.
#[derive(Clone)]
pub struct LocalSyncConfig {
    endpoint: String,
    peer_id: [u8; 16],
    scope: LocalSyncScope,
    tls: Option<WorkloadTlsClientConfig>,
    evidence_upload: Option<EvidenceUploadConfig>,
    local_artifact_versions: Vec<ArtifactVersion>,
}

/// Private local MCAP root plus out-of-band loopback upload capability.
#[derive(Clone)]
pub struct EvidenceUploadConfig {
    evidence_root: PathBuf,
    capability: String,
    upload_origin: String,
}

const EVIDENCE_UPLOAD_CAPABILITY_BINDING_DOMAIN: &[u8] =
    b"engram.edge.evidence-upload-capability-binding.v1\0";

/// Reloadable PEM files for one Edge workload mTLS identity.
#[derive(Clone)]
pub struct WorkloadTlsClientConfig {
    certificate_path: PathBuf,
    private_key_path: PathBuf,
    ca_certificate_path: PathBuf,
    server_name: String,
}

/// Stable, value-free local sync configuration failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalSyncConfigError {
    /// The endpoint violates its selected plaintext-local or HTTPS profile.
    InvalidEndpoint,
    /// The asserted peer identifier is not an RFC 4122 `UUIDv7`.
    InvalidPeerId,
    /// Workload certificate paths or the expected Hub DNS identity are invalid.
    InvalidTlsConfig,
    /// The Evidence root, upload capability, or expected upload origin is invalid.
    InvalidEvidenceUploadConfig,
    /// The local artifact inventory violates the bounded Draft profile.
    InvalidArtifactVersions,
}

impl Display for LocalSyncConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidEndpoint => "INVALID_ENDPOINT",
            Self::InvalidPeerId => "INVALID_PEER_ID",
            Self::InvalidTlsConfig => "INVALID_TLS_CONFIG",
            Self::InvalidEvidenceUploadConfig => "INVALID_EVIDENCE_UPLOAD_CONFIG",
            Self::InvalidArtifactVersions => "INVALID_ARTIFACT_VERSIONS",
        })
    }
}

impl std::error::Error for LocalSyncConfigError {}

impl Debug for LocalSyncConfig {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalSyncConfig")
            .field("endpoint", &"<redacted>")
            .field("peer_id", &"<redacted>")
            .field("scope", &self.scope)
            .field(
                "transport",
                &if self.tls.is_some() {
                    "mTLS"
                } else {
                    "plaintext"
                },
            )
            .field("evidence_upload", &self.evidence_upload.is_some())
            .field(
                "local_artifact_versions",
                &self.local_artifact_versions.len(),
            )
            .finish()
    }
}

impl Debug for EvidenceUploadConfig {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EvidenceUploadConfig")
            .field("evidence_root", &"<redacted>")
            .field("capability", &"<redacted>")
            .field("upload_origin", &"<redacted>")
            .finish()
    }
}

impl EvidenceUploadConfig {
    /// Validates one absolute private root, bounded visible-ASCII secret, and
    /// numeric-loopback HTTP upload origin.
    ///
    /// # Errors
    ///
    /// Rejects relative/root-only paths, capabilities outside 32–256 bytes, or
    /// a non-root/non-loopback upload origin.
    pub fn try_new(
        evidence_root: PathBuf,
        capability: String,
        upload_origin: &str,
    ) -> Result<Self, LocalSyncConfigError> {
        let upload_origin = canonical_local_upload_origin(upload_origin)?;
        if !evidence_root.is_absolute()
            || evidence_root.file_name().is_none()
            || !(32..=256).contains(&capability.len())
            || !capability.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
        {
            return Err(LocalSyncConfigError::InvalidEvidenceUploadConfig);
        }
        Ok(Self {
            evidence_root,
            capability,
            upload_origin,
        })
    }

    pub(crate) fn evidence_root(&self) -> &std::path::Path {
        &self.evidence_root
    }

    pub(crate) fn capability(&self) -> &str {
        &self.capability
    }

    pub(crate) fn capability_sha256(&self) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(EVIDENCE_UPLOAD_CAPABILITY_BINDING_DOMAIN);
        digest.update(self.capability.as_bytes());
        digest.finalize().into()
    }

    pub(crate) fn upload_origin(&self) -> &str {
        &self.upload_origin
    }
}

impl Debug for WorkloadTlsClientConfig {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkloadTlsClientConfig")
            .field("credential_files", &"<redacted>")
            .field("server_name", &self.server_name)
            .finish_non_exhaustive()
    }
}

impl WorkloadTlsClientConfig {
    /// Configures absolute PEM paths that are re-read for every connection.
    ///
    /// # Errors
    ///
    /// Rejects relative or directory-like paths and invalid DNS names.
    pub fn try_new(
        certificate_path: PathBuf,
        private_key_path: PathBuf,
        ca_certificate_path: PathBuf,
        server_name: String,
    ) -> Result<Self, LocalSyncConfigError> {
        if [&certificate_path, &private_key_path, &ca_certificate_path]
            .into_iter()
            .any(|path| !path.is_absolute() || path.file_name().is_none())
            || !valid_dns_name(&server_name)
        {
            return Err(LocalSyncConfigError::InvalidTlsConfig);
        }
        Ok(Self {
            certificate_path,
            private_key_path,
            ca_certificate_path,
            server_name,
        })
    }

    pub(crate) fn certificate_path(&self) -> &std::path::Path {
        &self.certificate_path
    }

    pub(crate) fn private_key_path(&self) -> &std::path::Path {
        &self.private_key_path
    }

    pub(crate) fn ca_certificate_path(&self) -> &std::path::Path {
        &self.ca_certificate_path
    }

    pub(crate) fn server_name(&self) -> &str {
        &self.server_name
    }
}

impl LocalSyncConfig {
    /// Validates an HTTP loopback endpoint and `UUIDv7` peer/Scope assertions.
    ///
    /// # Errors
    ///
    /// Returns a value-free failure for malformed, remote, encrypted, or
    /// non-v7 candidate configuration.
    pub fn try_new(
        endpoint: String,
        peer_id: [u8; 16],
        scope: LocalSyncScope,
    ) -> Result<Self, LocalSyncConfigError> {
        let uri = endpoint
            .parse::<Uri>()
            .map_err(|_| LocalSyncConfigError::InvalidEndpoint)?;
        let authority = uri
            .authority()
            .ok_or(LocalSyncConfigError::InvalidEndpoint)?;
        let host = authority
            .host()
            .parse::<IpAddr>()
            .map_err(|_| LocalSyncConfigError::InvalidEndpoint)?;
        let root_path = uri
            .path_and_query()
            .is_none_or(|path| matches!(path.as_str(), "" | "/"));
        if uri.scheme_str() != Some("http")
            || authority.port_u16().is_none()
            || !host.is_loopback()
            || !root_path
        {
            return Err(LocalSyncConfigError::InvalidEndpoint);
        }
        if !is_uuid_v7(peer_id) {
            return Err(LocalSyncConfigError::InvalidPeerId);
        }
        Ok(Self {
            endpoint,
            peer_id,
            scope,
            tls: None,
            evidence_upload: None,
            local_artifact_versions: Vec::new(),
        })
    }

    /// Validates an HTTPS endpoint with reloadable workload credentials.
    ///
    /// # Errors
    ///
    /// Rejects non-HTTPS, malformed, path-bearing, or non-UUIDv7 candidate
    /// configuration. Certificate contents are read only when connecting so a
    /// sidecar can atomically rotate the files between reconnects.
    pub fn try_new_mtls(
        endpoint: String,
        peer_id: [u8; 16],
        scope: LocalSyncScope,
        tls: WorkloadTlsClientConfig,
    ) -> Result<Self, LocalSyncConfigError> {
        let uri = endpoint
            .parse::<Uri>()
            .map_err(|_| LocalSyncConfigError::InvalidEndpoint)?;
        let authority = uri
            .authority()
            .ok_or(LocalSyncConfigError::InvalidEndpoint)?;
        let root_path = uri
            .path_and_query()
            .is_none_or(|path| matches!(path.as_str(), "" | "/"));
        if uri.scheme_str() != Some("https") || authority.host().is_empty() || !root_path {
            return Err(LocalSyncConfigError::InvalidEndpoint);
        }
        if !is_uuid_v7(peer_id) {
            return Err(LocalSyncConfigError::InvalidPeerId);
        }
        Ok(Self {
            endpoint,
            peer_id,
            scope,
            tls: Some(tls),
            evidence_upload: None,
            local_artifact_versions: Vec::new(),
        })
    }

    /// Enables the bounded local-only Evidence lane for this sync peer.
    #[must_use]
    pub fn with_evidence_upload(mut self, evidence_upload: EvidenceUploadConfig) -> Self {
        self.evidence_upload = Some(evidence_upload);
        self
    }

    /// Declares the Edge's current bounded artifact inventory for the next HELLO.
    ///
    /// The declaration is assertion-only and cannot suppress the Hub's complete
    /// site snapshot or authorize any artifact activation.
    ///
    /// # Errors
    ///
    /// Rejects malformed, duplicate, or oversized artifact collections.
    pub fn try_with_local_artifact_versions(
        mut self,
        versions: Vec<ArtifactVersion>,
    ) -> Result<Self, LocalSyncConfigError> {
        self.local_artifact_versions = canonicalize_artifact_versions(versions)
            .map_err(|_| LocalSyncConfigError::InvalidArtifactVersions)?;
        Ok(self)
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub(crate) const fn peer_id(&self) -> [u8; 16] {
        self.peer_id
    }

    pub(crate) const fn scope(&self) -> LocalSyncScope {
        self.scope
    }

    pub(crate) const fn tls(&self) -> Option<&WorkloadTlsClientConfig> {
        self.tls.as_ref()
    }

    pub(crate) const fn evidence_upload(&self) -> Option<&EvidenceUploadConfig> {
        self.evidence_upload.as_ref()
    }

    pub(crate) fn local_artifact_versions(&self) -> &[ArtifactVersion] {
        &self.local_artifact_versions
    }
}

fn is_uuid_v7(bytes: [u8; 16]) -> bool {
    let uuid = Uuid::from_bytes(bytes);
    uuid.get_version_num() == 7 && uuid.get_variant() == Variant::RFC4122
}

fn canonical_local_upload_origin(value: &str) -> Result<String, LocalSyncConfigError> {
    let uri = value
        .parse::<Uri>()
        .map_err(|_| LocalSyncConfigError::InvalidEvidenceUploadConfig)?;
    let authority = uri
        .authority()
        .ok_or(LocalSyncConfigError::InvalidEvidenceUploadConfig)?;
    let host = authority
        .host()
        .parse::<IpAddr>()
        .map_err(|_| LocalSyncConfigError::InvalidEvidenceUploadConfig)?;
    let root_path = uri
        .path_and_query()
        .is_none_or(|path| matches!(path.as_str(), "" | "/"));
    if uri.scheme_str() != Some("http")
        || authority.port_u16().is_none()
        || !host.is_loopback()
        || !root_path
    {
        return Err(LocalSyncConfigError::InvalidEvidenceUploadConfig);
    }
    Ok(format!("http://{authority}"))
}

fn valid_dns_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.trim() == value
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && label
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
        })
}
