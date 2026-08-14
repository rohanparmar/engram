//! Reconnecting, local-development-only Edge synchronization.
//!
//! This module deliberately exposes only the Event lane. Authenticated Hub
//! identity, Evidence transfer, update packages, remote backpressure, and
//! production acknowledgement authority remain fail-closed future work.

use std::fmt::{Debug, Display, Formatter};
use std::net::IpAddr;

use axum::http::Uri;
use uuid::{Uuid, Variant};

mod client;
pub mod protocol;
pub mod store;

pub(crate) use client::run_reconnecting_local_event_sync;
pub use client::{synchronize_local_events_until_idle, LocalSyncError, LocalSyncRunSummary};

use protocol::LocalSyncScope;

/// Explicit local-only peer and Scope assertion for the candidate transport.
///
/// This is configuration, not authenticated server identity. M3-006 owns that
/// production trust boundary.
#[derive(Clone)]
pub struct LocalSyncConfig {
    endpoint: String,
    peer_id: [u8; 16],
    scope: LocalSyncScope,
}

/// Stable, value-free local sync configuration failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalSyncConfigError {
    /// The endpoint is not an explicit HTTP loopback address with a port.
    InvalidEndpoint,
    /// The asserted peer identifier is not an RFC 4122 `UUIDv7`.
    InvalidPeerId,
}

impl Display for LocalSyncConfigError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidEndpoint => "INVALID_ENDPOINT",
            Self::InvalidPeerId => "INVALID_PEER_ID",
        })
    }
}

impl std::error::Error for LocalSyncConfigError {}

impl Debug for LocalSyncConfig {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalSyncConfig")
            .field("endpoint", &"<loopback>")
            .field("peer_id", &"<redacted>")
            .field("scope", &self.scope)
            .finish()
    }
}

impl LocalSyncConfig {
    /// Validates an HTTP loopback endpoint and `UUIDv7` peer/Scope assertions.
    ///
    /// # Errors
    ///
    /// Returns a value-free failure for malformed, remote, encrypted, or
    /// non-v7 candidate configuration. TLS is deliberately unavailable until
    /// M3-006.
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
        })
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
}

fn is_uuid_v7(bytes: [u8; 16]) -> bool {
    let uuid = Uuid::from_bytes(bytes);
    uuid.get_version_num() == 7 && uuid.get_variant() == Variant::RFC4122
}
