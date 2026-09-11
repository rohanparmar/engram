//! Event-first MCAP evidence catalog facade.

mod local_manifest;
pub(crate) mod native_documents;
mod postgres;
mod presigned_manifest;
mod remote;
mod site;

#[cfg(test)]
mod native_documents_tests;

pub use local_manifest::{
    load_local_site_mcap_catalog, open_existing_local_site_mcap_catalog,
    LocalEvidenceManifestError, LocalManifestEvidencePolicy, ManifestEvidencePolicy,
    ManifestMcapSource,
};
pub use postgres::PostgresMcapCatalogStore;
pub use presigned_manifest::{load_presigned_site_mcap_catalog, PresignedEvidenceManifestError};
pub use remote::PresignedGetSource;
pub use site::{LocalSiteMcapCatalog, SiteMcapCatalog};

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::http::Uri;
use engram_core::proto::{EventEnvelope, EvidenceReference};
use engram_evidence::{
    CatalogError, CatalogedMcap, ChannelId, ContentSha256, EvidenceId, McapChannel, McapMessage,
    McapSelection, PrivacyClass, ResolvedEvidence, StableLocator,
};
use engram_mcap_adapter::{
    index_file, AdapterByteSha256, IndexError, IndexLimits, LimitKind, PathErrorKind, RawMcapIndex,
};
use prost::Message;
use sha2::{Digest, Sha256};

const MAX_PRESIGNED_URL_BYTES: usize = 8_192;
const MAX_PURPOSE_BYTES: usize = 256;

/// Authenticated tenant/site/actor/purpose facts installed by the caller.
#[derive(Clone, Eq, PartialEq)]
pub struct EvidenceAccessContext {
    tenant_id: [u8; 16],
    site_id: [u8; 16],
    actor_id: [u8; 16],
    purpose: String,
}

impl EvidenceAccessContext {
    /// Builds a bounded access context after request authentication.
    ///
    /// # Errors
    ///
    /// Rejects empty, surrounding-whitespace, control-bearing, or over-budget
    /// purposes. Policy verification still belongs to [`EvidenceAccessPolicy`].
    pub fn new(
        tenant_id: [u8; 16],
        site_id: [u8; 16],
        actor_id: [u8; 16],
        purpose: &str,
    ) -> Result<Self, EvidenceCatalogError> {
        if purpose.is_empty()
            || purpose.len() > MAX_PURPOSE_BYTES
            || purpose.trim() != purpose
            || purpose.chars().any(char::is_control)
        {
            return Err(EvidenceCatalogError::InvalidContext);
        }
        Ok(Self {
            tenant_id,
            site_id,
            actor_id,
            purpose: purpose.to_owned(),
        })
    }

    #[must_use]
    pub const fn tenant_id(&self) -> &[u8; 16] {
        &self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> &[u8; 16] {
        &self.site_id
    }

    #[must_use]
    pub const fn actor_id(&self) -> &[u8; 16] {
        &self.actor_id
    }

    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }
}

impl Debug for EvidenceAccessContext {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EvidenceAccessContext")
            .field("tenant_id", &"[REDACTED]")
            .field("site_id", &"[REDACTED]")
            .field("actor_id", &"[REDACTED]")
            .field("purpose", &"[REDACTED]")
            .finish()
    }
}

/// Catalog operation independently authorized before evidence I/O.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceOperation {
    Index,
    OpenEventReference,
}

/// Policy port invoked on the real index and open paths before storage I/O.
pub trait EvidenceAccessPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool;

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool;

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool;
}

impl<P: EvidenceAccessPolicy + ?Sized> EvidenceAccessPolicy for Box<P> {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        (**self).authorize_catalog_lookup(context, operation, evidence_id)
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        (**self).authorize(context, operation, evidence_id, privacy)
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        (**self).authorize_source(context, operation, evidence_id, locator)
    }
}

/// Default production shape: no policy authority means no evidence access.
#[derive(Clone, Copy, Debug, Default)]
pub struct DenyAllEvidencePolicy;

impl EvidenceAccessPolicy for DenyAllEvidencePolicy {
    fn authorize_catalog_lookup(
        &self,
        _context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        _evidence_id: EvidenceId,
    ) -> bool {
        false
    }

    fn authorize(
        &self,
        _context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        _evidence_id: EvidenceId,
        _privacy: PrivacyClass,
    ) -> bool {
        false
    }

    fn authorize_source(
        &self,
        _context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        _evidence_id: EvidenceId,
        _locator: &StableLocator,
    ) -> bool {
        false
    }
}

/// Parent evidence facts that must be known before source I/O.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvidenceObjectAuthority {
    content: ContentSha256,
    file_bytes: u64,
    privacy: PrivacyClass,
}

impl EvidenceObjectAuthority {
    #[must_use]
    pub const fn new(content: ContentSha256, file_bytes: u64, privacy: PrivacyClass) -> Self {
        Self {
            content,
            file_bytes,
            privacy,
        }
    }

    #[must_use]
    pub const fn content(self) -> ContentSha256 {
        self.content
    }

    #[must_use]
    pub const fn file_bytes(self) -> u64 {
        self.file_bytes
    }

    #[must_use]
    pub const fn privacy(self) -> PrivacyClass {
        self.privacy
    }
}

/// Durable catalog seam used by the event-first facade.
#[allow(
    async_fn_in_trait,
    reason = "the generic store is never used as a trait object"
)]
pub trait McapCatalogStore {
    async fn authority(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<EvidenceObjectAuthority>, EvidenceCatalogError>;

    async fn load(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<CatalogedMcap>, EvidenceCatalogError>;

    async fn fingerprint(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<ContentSha256>, EvidenceCatalogError>;

    async fn publish(
        &mut self,
        context: &EvidenceAccessContext,
        request: &IndexMcap,
        raw: &RawMcapIndex,
        candidate: &CatalogedMcap,
    ) -> Result<bool, EvidenceCatalogError>;

    async fn bind_event_reference(
        &mut self,
        context: &EvidenceAccessContext,
        exact_event_wire: &[u8],
        reference: &CatalogEventReference,
    ) -> Result<(), EvidenceCatalogError>;
}

/// Cloneable candidate store used by unit tests and local single-process flows.
#[derive(Clone, Default)]
pub struct InMemoryMcapCatalogStore {
    entries: Arc<Mutex<HashMap<CatalogKey, StoredCatalog>>>,
    references: Arc<Mutex<HashMap<EventReferenceKey, CatalogEventReference>>>,
}

#[derive(Clone)]
struct StoredCatalog {
    catalog: CatalogedMcap,
    fingerprint: ContentSha256,
}

impl McapCatalogStore for InMemoryMcapCatalogStore {
    #[allow(
        clippy::unused_async,
        reason = "matches the PostgreSQL store call shape"
    )]
    async fn authority(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<EvidenceObjectAuthority>, EvidenceCatalogError> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        Ok(entries
            .get(&CatalogKey::new(context, evidence_id))
            .map(|stored| {
                EvidenceObjectAuthority::new(
                    stored.catalog.content(),
                    stored.catalog.file_bytes(),
                    stored.catalog.privacy(),
                )
            }))
    }

    #[allow(
        clippy::unused_async,
        reason = "matches the PostgreSQL store call shape"
    )]
    async fn load(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<CatalogedMcap>, EvidenceCatalogError> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        Ok(entries
            .get(&CatalogKey::new(context, evidence_id))
            .map(|stored| stored.catalog.clone()))
    }

    #[allow(
        clippy::unused_async,
        reason = "matches the PostgreSQL store call shape"
    )]
    async fn fingerprint(
        &mut self,
        context: &EvidenceAccessContext,
        evidence_id: EvidenceId,
    ) -> Result<Option<ContentSha256>, EvidenceCatalogError> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        Ok(entries
            .get(&CatalogKey::new(context, evidence_id))
            .map(|stored| stored.fingerprint))
    }

    #[allow(
        clippy::unused_async,
        reason = "matches the PostgreSQL store call shape"
    )]
    async fn publish(
        &mut self,
        context: &EvidenceAccessContext,
        request: &IndexMcap,
        raw: &RawMcapIndex,
        candidate: &CatalogedMcap,
    ) -> Result<bool, EvidenceCatalogError> {
        let key = CatalogKey::new(context, request.evidence_id);
        let fingerprint = catalog_fingerprint(raw);
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        if let Some(existing) = entries.get(&key) {
            if existing.catalog == *candidate && existing.fingerprint == fingerprint {
                return Ok(true);
            }
            return Err(EvidenceCatalogError::CatalogConflict);
        }
        entries.insert(
            key,
            StoredCatalog {
                catalog: candidate.clone(),
                fingerprint,
            },
        );
        Ok(false)
    }

    #[allow(
        clippy::unused_async,
        reason = "matches the PostgreSQL store call shape"
    )]
    async fn bind_event_reference(
        &mut self,
        context: &EvidenceAccessContext,
        _exact_event_wire: &[u8],
        reference: &CatalogEventReference,
    ) -> Result<(), EvidenceCatalogError> {
        let key = EventReferenceKey::new(context, reference);
        let mut references = self
            .references
            .lock()
            .map_err(|_| EvidenceCatalogError::StorageUnavailable)?;
        if let Some(existing) = references.get(&key) {
            return if existing == reference {
                Ok(())
            } else {
                Err(EvidenceCatalogError::CatalogConflict)
            };
        }
        references.insert(key, reference.clone());
        Ok(())
    }
}

/// One catalog ingestion request. It references existing evidence and cannot upload it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexMcap {
    pub evidence_id: EvidenceId,
    pub locator: StableLocator,
    pub expected_content: Option<ContentSha256>,
    pub privacy: PrivacyClass,
}

/// Exact normalized projection of one admitted event reference.
#[derive(Clone, Eq, PartialEq)]
pub struct CatalogEventReference {
    event_id: [u8; 16],
    reference_ordinal: u8,
    evidence_id: EvidenceId,
    topic: String,
    time_mode: CatalogTimeMode,
    time_start_ns: Option<u64>,
    time_end_exclusive_ns: Option<u64>,
    frame_start: Option<u64>,
    frame_end_exclusive: Option<u64>,
}

impl Debug for CatalogEventReference {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CatalogEventReference")
            .field("event_id", &"[REDACTED]")
            .field("reference_ordinal", &self.reference_ordinal)
            .field("evidence_id", &self.evidence_id)
            .field("topic", &"[REDACTED]")
            .field("time_mode", &self.time_mode)
            .field("time_start_present", &self.time_start_ns.is_some())
            .field(
                "time_end_exclusive_present",
                &self.time_end_exclusive_ns.is_some(),
            )
            .field("frame_start_present", &self.frame_start.is_some())
            .field(
                "frame_end_exclusive_present",
                &self.frame_end_exclusive.is_some(),
            )
            .finish()
    }
}

impl CatalogEventReference {
    fn from_event(
        event: &EventEnvelope,
        reference_ordinal: usize,
        reference: &EvidenceReference,
    ) -> Result<Self, EvidenceCatalogError> {
        let event_id: [u8; 16] = event
            .event_id
            .as_slice()
            .try_into()
            .map_err(|_| EvidenceCatalogError::InvalidReference)?;
        let reference_ordinal =
            u8::try_from(reference_ordinal).map_err(|_| EvidenceCatalogError::InvalidReference)?;
        let evidence_id = evidence_id(reference)?;
        event_selection(reference)?;
        let (time_mode, time_start_ns, time_end_exclusive_ns) =
            match (&reference.start_time, &reference.end_time) {
                (None, None) => (CatalogTimeMode::All, None, None),
                (Some(start), None) => (CatalogTimeMode::Point, Some(timestamp_ns(start)?), None),
                (Some(start), Some(end)) => (
                    CatalogTimeMode::HalfOpen,
                    Some(timestamp_ns(start)?),
                    Some(timestamp_ns(end)?),
                ),
                (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
            };
        let (frame_start, frame_end_exclusive) = match (reference.frame_start, reference.frame_end)
        {
            (None, None) => (None, None),
            (Some(start), None) => (
                Some(start),
                Some(
                    start
                        .checked_add(1)
                        .ok_or(EvidenceCatalogError::InvalidReference)?,
                ),
            ),
            (Some(start), Some(end)) => (Some(start), Some(end)),
            (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
        };
        Ok(Self {
            event_id,
            reference_ordinal,
            evidence_id,
            topic: reference.channel_or_topic.clone(),
            time_mode,
            time_start_ns,
            time_end_exclusive_ns,
            frame_start,
            frame_end_exclusive,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CatalogTimeMode {
    All,
    Point,
    HalfOpen,
}

/// Read authority supplied for one index or open operation.
#[derive(Clone, Eq, PartialEq)]
pub enum ReadCapability {
    /// Resolve through the stable catalog locator and server-side credentials.
    CatalogLocator,
    /// Use one transient HTTPS bearer capability without changing catalog identity.
    Presigned(PresignedReadCapability),
}

impl Debug for ReadCapability {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::CatalogLocator => "CatalogLocator",
            Self::Presigned(_) => "Presigned([REDACTED])",
        })
    }
}

/// Transient read-only bearer capability. It is deliberately not serializable.
#[derive(Clone, Eq, PartialEq)]
pub struct PresignedReadCapability {
    url: String,
    uri: Uri,
    expires_at_unix_seconds: u64,
}

impl PresignedReadCapability {
    /// Builds a bounded HTTPS GET capability.
    ///
    /// # Errors
    ///
    /// Rejects malformed or non-HTTPS absolute URIs, missing or empty queries,
    /// user information, authority escapes, fragments, controls, and
    /// over-budget values. Path and query contents remain opaque; provider,
    /// signature, and maximum-TTL policy belong to the concrete transport.
    pub fn new(url: &str, expires_at_unix_seconds: u64) -> Result<Self, EvidenceCatalogError> {
        if url.is_empty()
            || url.len() > MAX_PRESIGNED_URL_BYTES
            || url.contains('#')
            || url.chars().any(char::is_control)
        {
            return Err(EvidenceCatalogError::InvalidCapability);
        }
        let uri = url
            .parse::<Uri>()
            .map_err(|_| EvidenceCatalogError::InvalidCapability)?;
        let authority = uri
            .authority()
            .ok_or(EvidenceCatalogError::InvalidCapability)?;
        if uri.scheme_str() != Some("https")
            || uri.host().is_none_or(str::is_empty)
            || authority.as_str().contains('@')
            || authority.as_str().contains('%')
            || !authority_has_valid_optional_port(authority)
            || uri.query().is_none_or(str::is_empty)
        {
            return Err(EvidenceCatalogError::InvalidCapability);
        }
        Ok(Self {
            url: url.to_owned(),
            uri,
            expires_at_unix_seconds,
        })
    }

    /// Validates this capability immediately before one S3-compatible GET.
    ///
    /// The current stable endpoint must use HTTPS and have exactly the same
    /// authority bytes as the presigned URI. Object-key encoding, query
    /// semantics, issuer trust, and maximum TTL remain transport and policy
    /// decisions.
    ///
    /// # Errors
    ///
    /// Rejects non-S3 locators, non-HTTPS or different endpoint authorities,
    /// and capabilities at or beyond their injected expiry boundary.
    pub fn validate_for_s3_get_at(
        &self,
        locator: &StableLocator,
        now_unix_seconds: u64,
    ) -> Result<PresignedGetPreflight<'_>, EvidenceCatalogError> {
        let StableLocator::S3Compatible(locator) = locator else {
            return Err(EvidenceCatalogError::InvalidCapability);
        };
        let locator_authority = locator
            .endpoint_origin()
            .strip_prefix("https://")
            .ok_or(EvidenceCatalogError::InvalidCapability)?;
        if self.uri.authority().map(axum::http::uri::Authority::as_str) != Some(locator_authority)
            || now_unix_seconds >= self.expires_at_unix_seconds
        {
            return Err(EvidenceCatalogError::InvalidCapability);
        }
        Ok(PresignedGetPreflight { capability: self })
    }

    #[must_use]
    pub const fn expires_at_unix_seconds(&self) -> u64 {
        self.expires_at_unix_seconds
    }
}

fn authority_has_valid_optional_port(authority: &axum::http::uri::Authority) -> bool {
    let Some(suffix) = authority.as_str().strip_prefix(authority.host()) else {
        return false;
    };
    if suffix.is_empty() {
        return true;
    }
    suffix.strip_prefix(':').is_some_and(|raw_port| {
        authority
            .port()
            .is_some_and(|port| port.as_str() == raw_port)
    })
}

impl Debug for PresignedReadCapability {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PresignedReadCapability")
            .field("url", &"[REDACTED]")
            .field("uri", &"[REDACTED]")
            .field("expires_at_unix_seconds", &self.expires_at_unix_seconds)
            .finish()
    }
}

/// Structurally valid, authority-matched presigned GET preflight.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct PresignedGetPreflight<'a> {
    capability: &'a PresignedReadCapability,
}

impl PresignedGetPreflight<'_> {
    /// Rechecks expiry and returns the exact, uninterpreted URI bytes.
    ///
    /// Concrete transports must call this immediately before every dispatch or
    /// retry rather than retaining a previously released bearer.
    ///
    /// # Errors
    ///
    /// Rejects capabilities at or beyond their injected expiry boundary.
    pub fn request_uri_at(&self, now_unix_seconds: u64) -> Result<&str, EvidenceCatalogError> {
        if now_unix_seconds >= self.capability.expires_at_unix_seconds {
            return Err(EvidenceCatalogError::InvalidCapability);
        }
        Ok(&self.capability.url)
    }
}

impl Debug for PresignedGetPreflight<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PresignedGetPreflight")
            .field("request_uri", &"[REDACTED]")
            .finish()
    }
}

/// Authoritative whole-object facts a source must enforce while reading.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct ExpectedMcapObject {
    content: ContentSha256,
    file_bytes: Option<u64>,
}

impl ExpectedMcapObject {
    #[must_use]
    pub const fn new(content: ContentSha256, file_bytes: Option<u64>) -> Self {
        Self {
            content,
            file_bytes,
        }
    }

    #[must_use]
    pub const fn content(self) -> ContentSha256 {
        self.content
    }

    /// Returns the cataloged byte count when this is a replay/read, or `None`
    /// for a first digest-authorized index candidate.
    #[must_use]
    pub const fn file_bytes(self) -> Option<u64> {
        self.file_bytes
    }
}

impl Debug for ExpectedMcapObject {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ExpectedMcapObject")
            .field("content", &"[REDACTED]")
            .field("file_bytes_present", &self.file_bytes.is_some())
            .finish()
    }
}

/// Narrow source port hidden behind [`EvidenceCatalog`].
pub trait McapIndexSource {
    /// Reads, verifies, and indexes one locator through the supplied capability.
    ///
    /// # Errors
    ///
    /// Returns only stable catalog failures; adapters must not leak locators,
    /// bearer queries, object keys, or parser-controlled values.
    fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> impl Future<Output = Result<RawMcapIndex, EvidenceCatalogError>> + Send;
}

/// Descriptor-safe local filesystem source beneath one configured root.
#[derive(Clone)]
pub struct LocalMcapSource {
    root_id: String,
    root: PathBuf,
    limits: IndexLimits,
}

impl LocalMcapSource {
    /// Creates one local source root.
    ///
    /// # Errors
    ///
    /// Rejects non-absolute roots and invalid logical root IDs before I/O.
    pub fn new(
        root_id: &str,
        root: impl Into<PathBuf>,
        limits: IndexLimits,
    ) -> Result<Self, EvidenceCatalogError> {
        let root = root.into();
        if !root.is_absolute()
            || engram_evidence::LocalLocator::new(root_id, "validation.mcap").is_err()
        {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        Ok(Self {
            root_id: root_id.to_owned(),
            root,
            limits,
        })
    }
}

impl McapIndexSource for LocalMcapSource {
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        if !matches!(capability, ReadCapability::CatalogLocator) {
            return Err(EvidenceCatalogError::UnsupportedSource);
        }
        let StableLocator::Local(locator) = locator else {
            return Err(EvidenceCatalogError::UnsupportedSource);
        };
        if locator.root_id() != self.root_id {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        let expected_content = AdapterByteSha256::from_bytes(*expected.content().as_bytes());
        let root = self.root.clone();
        let relative_path = PathBuf::from(locator.relative_path());
        let limits = self.limits.clone();
        tokio::task::spawn_blocking(move || {
            let raw = index_file(&root, &relative_path, Some(expected_content), &limits)
                .map_err(|error| map_index_error(&error))?;
            if expected
                .file_bytes()
                .is_some_and(|file_bytes| file_bytes != raw.file_bytes)
            {
                return Err(EvidenceCatalogError::ContentChanged);
            }
            Ok(raw)
        })
        .await
        .map_err(|_| EvidenceCatalogError::StorageUnavailable)?
    }
}

/// Deep event-first facade over source indexing and exact selector resolution.
pub struct EvidenceCatalog<Source, Policy = DenyAllEvidencePolicy, Store = InMemoryMcapCatalogStore>
{
    source: Source,
    policy: Policy,
    store: Store,
}

impl<Source: McapIndexSource>
    EvidenceCatalog<Source, DenyAllEvidencePolicy, InMemoryMcapCatalogStore>
{
    #[must_use]
    pub fn new(source: Source) -> Self {
        Self {
            source,
            policy: DenyAllEvidencePolicy,
            store: InMemoryMcapCatalogStore::default(),
        }
    }
}

impl<Source: McapIndexSource, Policy: EvidenceAccessPolicy>
    EvidenceCatalog<Source, Policy, InMemoryMcapCatalogStore>
{
    #[must_use]
    pub fn with_policy(source: Source, policy: Policy) -> Self {
        Self {
            source,
            policy,
            store: InMemoryMcapCatalogStore::default(),
        }
    }
}

impl<Source, Policy, Store> EvidenceCatalog<Source, Policy, Store> {
    #[must_use]
    pub fn with_policy_and_store(source: Source, policy: Policy, store: Store) -> Self {
        Self {
            source,
            policy,
            store,
        }
    }
}

impl<Source, Policy, Store> EvidenceCatalog<Source, Policy, Store>
where
    Source: McapIndexSource,
    Policy: EvidenceAccessPolicy,
    Store: McapCatalogStore,
{
    /// Indexes an existing MCAP object atomically in this candidate catalog.
    ///
    /// Exact replay returns the existing identity. A changed object or a
    /// conflicting request for the same evidence ID fails closed.
    ///
    /// # Errors
    ///
    /// Returns a stable source, parse, limit, conflict, or catalog error.
    pub async fn index_mcap(
        &mut self,
        context: &EvidenceAccessContext,
        request: &IndexMcap,
        capability: &ReadCapability,
    ) -> Result<IndexReceipt, EvidenceCatalogError> {
        if !self.policy.authorize_catalog_lookup(
            context,
            EvidenceOperation::Index,
            request.evidence_id,
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let authority = self.store.authority(context, request.evidence_id).await?;
        if authority.is_some_and(|authority| authority.privacy() != request.privacy) {
            return Err(EvidenceCatalogError::CatalogConflict);
        }
        let authoritative_privacy =
            authority.map_or(request.privacy, EvidenceObjectAuthority::privacy);
        if !self.policy.authorize(
            context,
            EvidenceOperation::Index,
            request.evidence_id,
            authoritative_privacy,
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        if !self.policy.authorize_source(
            context,
            EvidenceOperation::Index,
            request.evidence_id,
            &request.locator,
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let existing = self.store.load(context, request.evidence_id).await?;
        if existing.as_ref().is_some_and(|catalog| {
            request
                .expected_content
                .is_some_and(|expected| expected != catalog.content())
        }) {
            return Err(EvidenceCatalogError::CatalogConflict);
        }
        if let Some(authority) = authority {
            if request
                .expected_content
                .is_some_and(|expected| expected != authority.content())
                || existing.as_ref().is_some_and(|catalog| {
                    catalog.content() != authority.content()
                        || catalog.file_bytes() != authority.file_bytes()
                        || catalog.locator() != &request.locator
                })
            {
                return Err(EvidenceCatalogError::CatalogConflict);
            }
        }
        let expected_content = authority
            .map(EvidenceObjectAuthority::content)
            .or_else(|| existing.as_ref().map(CatalogedMcap::content))
            .or(request.expected_content)
            .ok_or(EvidenceCatalogError::CatalogConflict)?;
        let expected_file_bytes = authority
            .map(EvidenceObjectAuthority::file_bytes)
            .or_else(|| existing.as_ref().map(CatalogedMcap::file_bytes));
        let expected = ExpectedMcapObject::new(expected_content, expected_file_bytes);
        let raw = self
            .source
            .index(&request.locator, capability, expected)
            .await?;
        verify_expected_object(expected, &raw)?;
        let candidate = catalog_from_raw(request, &raw)?;
        let replayed = self
            .store
            .publish(context, request, &raw, &candidate)
            .await?;
        Ok(IndexReceipt::from_catalog(&candidate, replayed))
    }

    /// Opens one exact, immutable event reference by its signed ordinal.
    ///
    /// The caller cannot supply a reconstructed selector: this method loads it
    /// directly from the event object, verifies the current evidence digest,
    /// and resolves every supplied selector axis conjunctively.
    ///
    /// # Errors
    ///
    /// Fails closed for a missing/invalid reference, absent catalog, changed
    /// bytes, ambiguous selector, or source failure.
    pub async fn open_event_reference(
        &mut self,
        context: &EvidenceAccessContext,
        exact_event_wire: &[u8],
        event: &EventEnvelope,
        reference_ordinal: usize,
        capability: &ReadCapability,
    ) -> Result<ResolvedEvidence, EvidenceCatalogError> {
        let admitted_event = EventEnvelope::decode(exact_event_wire)
            .map_err(|_| EvidenceCatalogError::InvalidReference)?;
        if admitted_event != *event {
            return Err(EvidenceCatalogError::InvalidReference);
        }
        if !event_scope_matches(context, event) {
            return Err(EvidenceCatalogError::ScopeMismatch);
        }
        let reference = event
            .evidence_refs
            .get(reference_ordinal)
            .ok_or(EvidenceCatalogError::InvalidReference)?;
        let projection = CatalogEventReference::from_event(event, reference_ordinal, reference)?;
        let evidence_id = projection.evidence_id;
        if !self.policy.authorize_catalog_lookup(
            context,
            EvidenceOperation::OpenEventReference,
            evidence_id,
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let catalog = self
            .store
            .load(context, evidence_id)
            .await?
            .ok_or(EvidenceCatalogError::NotFound)?;
        if !self.policy.authorize(
            context,
            EvidenceOperation::OpenEventReference,
            evidence_id,
            catalog.privacy(),
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        if !self.policy.authorize_source(
            context,
            EvidenceOperation::OpenEventReference,
            evidence_id,
            catalog.locator(),
        ) {
            return Err(EvidenceCatalogError::PolicyDenied);
        }
        let selection = event_selection(reference)?;
        let bound = catalog.reference(selection).map_err(map_catalog_error)?;
        let expected = ExpectedMcapObject::new(catalog.content(), Some(catalog.file_bytes()));
        let raw = self
            .source
            .index(catalog.locator(), capability, expected)
            .await?;
        verify_expected_object(expected, &raw)?;
        let stored_fingerprint = self
            .store
            .fingerprint(context, evidence_id)
            .await?
            .ok_or(EvidenceCatalogError::Corrupt)?;
        if stored_fingerprint != catalog_fingerprint(&raw) {
            return Err(EvidenceCatalogError::Corrupt);
        }
        let observed_catalog = catalog_from_raw(
            &IndexMcap {
                evidence_id,
                locator: catalog.locator().clone(),
                expected_content: Some(catalog.content()),
                privacy: catalog.privacy(),
            },
            &raw,
        )?;
        if observed_catalog != catalog {
            return Err(EvidenceCatalogError::Corrupt);
        }
        let observed = ContentSha256::from_bytes(*raw.byte_integrity_sha256.as_bytes());
        let resolved = catalog
            .resolve(&bound, observed)
            .map_err(map_catalog_error)?;
        self.store
            .bind_event_reference(context, exact_event_wire, &projection)
            .await?;
        Ok(resolved)
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct CatalogKey {
    tenant: [u8; 16],
    site: [u8; 16],
    evidence: EvidenceId,
}

impl CatalogKey {
    const fn new(context: &EvidenceAccessContext, evidence_id: EvidenceId) -> Self {
        Self {
            tenant: *context.tenant_id(),
            site: *context.site_id(),
            evidence: evidence_id,
        }
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct EventReferenceKey {
    tenant: [u8; 16],
    site: [u8; 16],
    event: [u8; 16],
    ordinal: u8,
}

impl EventReferenceKey {
    const fn new(context: &EvidenceAccessContext, reference: &CatalogEventReference) -> Self {
        Self {
            tenant: *context.tenant_id(),
            site: *context.site_id(),
            event: reference.event_id,
            ordinal: reference.reference_ordinal,
        }
    }
}

/// Immutable index receipt safe to return after publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndexReceipt {
    evidence_id: EvidenceId,
    content: ContentSha256,
    file_bytes: u64,
    channel_count: usize,
    message_count: usize,
    replayed: bool,
}

impl IndexReceipt {
    fn from_catalog(catalog: &CatalogedMcap, replayed: bool) -> Self {
        Self {
            evidence_id: catalog.evidence_id(),
            content: catalog.content(),
            file_bytes: catalog.file_bytes(),
            channel_count: catalog.channel_count(),
            message_count: catalog.message_count(),
            replayed,
        }
    }

    #[must_use]
    pub const fn evidence_id(self) -> EvidenceId {
        self.evidence_id
    }

    #[must_use]
    pub const fn content(self) -> ContentSha256 {
        self.content
    }

    #[must_use]
    pub const fn file_bytes(self) -> u64 {
        self.file_bytes
    }

    #[must_use]
    pub const fn channel_count(self) -> usize {
        self.channel_count
    }

    #[must_use]
    pub const fn message_count(self) -> usize {
        self.message_count
    }

    #[must_use]
    pub const fn replayed(self) -> bool {
        self.replayed
    }
}

/// Stable value-free failure at the evidence facade.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceCatalogError {
    InvalidContext,
    InvalidCapability,
    InvalidSource,
    InvalidReference,
    NotFound,
    SelectionEmpty,
    SelectionAmbiguous,
    ContentChanged,
    Corrupt,
    LimitExceeded,
    StorageUnavailable,
    UnsupportedSource,
    CatalogConflict,
    ScopeMismatch,
    PolicyDenied,
}

impl Display for EvidenceCatalogError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "evidence access context is invalid",
            Self::InvalidCapability => "evidence read capability is invalid",
            Self::InvalidSource => "evidence source is invalid",
            Self::InvalidReference => "event evidence reference is invalid",
            Self::NotFound => "evidence is unavailable",
            Self::SelectionEmpty => "evidence selection has no matching message",
            Self::SelectionAmbiguous => "evidence selection is ambiguous",
            Self::ContentChanged => "cataloged evidence content changed",
            Self::Corrupt => "evidence content is corrupt",
            Self::LimitExceeded => "evidence resource limit exceeded",
            Self::StorageUnavailable => "evidence storage is unavailable",
            Self::UnsupportedSource => "evidence source is unsupported",
            Self::CatalogConflict => "evidence identity conflicts with the catalog",
            Self::ScopeMismatch => "event evidence scope does not match the access context",
            Self::PolicyDenied => "evidence access policy denied the operation",
        })
    }
}

impl Error for EvidenceCatalogError {}

fn event_scope_matches(context: &EvidenceAccessContext, event: &EventEnvelope) -> bool {
    event.tenant_id.as_slice() == context.tenant_id()
        && event.site_id.as_slice() == context.site_id()
}

fn catalog_fingerprint(raw: &RawMcapIndex) -> ContentSha256 {
    let mut digest = Sha256::new();
    digest.update(b"engram-mcap-catalog-v0\0");
    digest.update(raw.byte_integrity_sha256.as_bytes());
    hash_u64(&mut digest, raw.file_bytes);
    hash_len(&mut digest, raw.schemas.len());
    for schema in &raw.schemas {
        digest.update([1]);
        hash_u64(&mut digest, schema.record_ordinal);
        digest.update(schema.id.to_be_bytes());
        hash_text(&mut digest, &schema.name);
        hash_text(&mut digest, &schema.encoding);
        hash_u64(&mut digest, schema.data_bytes);
        digest.update(schema.data_byte_sha256.as_bytes());
    }
    hash_len(&mut digest, raw.channels.len());
    for channel in &raw.channels {
        digest.update([2]);
        hash_u64(&mut digest, channel.record_ordinal);
        digest.update(channel.id.to_be_bytes());
        digest.update(channel.schema_id.to_be_bytes());
        hash_text(&mut digest, &channel.topic);
        hash_text(&mut digest, &channel.message_encoding);
        hash_len(&mut digest, channel.metadata.len());
        for (key, value) in &channel.metadata {
            hash_text(&mut digest, key);
            hash_text(&mut digest, value);
        }
    }
    hash_len(&mut digest, raw.messages.len());
    for message in &raw.messages {
        digest.update([3]);
        hash_u64(&mut digest, message.record_ordinal);
        hash_u64(&mut digest, message.message_ordinal);
        hash_u64(&mut digest, message.channel_message_ordinal);
        digest.update(message.channel_id.to_be_bytes());
        digest.update(message.sequence.to_be_bytes());
        hash_u64(&mut digest, message.log_time_ns);
        hash_u64(&mut digest, message.publish_time_ns);
        hash_u64(&mut digest, message.data_bytes);
        digest.update(message.data_byte_sha256.as_bytes());
    }
    hash_len(&mut digest, raw.metadata.len());
    for metadata in &raw.metadata {
        digest.update([4]);
        hash_u64(&mut digest, metadata.record_ordinal);
        hash_text(&mut digest, &metadata.name);
        hash_len(&mut digest, metadata.fields.len());
        for (key, value) in &metadata.fields {
            hash_text(&mut digest, key);
            hash_text(&mut digest, value);
        }
    }
    ContentSha256::from_bytes(digest.finalize().into())
}

fn hash_len(digest: &mut Sha256, length: usize) {
    hash_u64(digest, u64::try_from(length).unwrap_or(u64::MAX));
}

fn hash_text(digest: &mut Sha256, value: &str) {
    hash_len(digest, value.len());
    digest.update(value.as_bytes());
}

fn hash_u64(digest: &mut Sha256, value: u64) {
    digest.update(value.to_be_bytes());
}

fn catalog_from_raw(
    request: &IndexMcap,
    raw: &RawMcapIndex,
) -> Result<CatalogedMcap, EvidenceCatalogError> {
    let channels = raw
        .channels
        .iter()
        .map(|channel| {
            McapChannel::new(
                ChannelId::new(channel.id),
                &channel.topic,
                &channel.message_encoding,
                channel.metadata.clone(),
            )
            .map_err(map_catalog_error)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let messages = raw
        .messages
        .iter()
        .map(|message| {
            McapMessage::new(
                message.channel_id,
                message.message_ordinal,
                message.channel_message_ordinal,
                message.log_time_ns,
                message.publish_time_ns,
            )
        })
        .collect();
    let content = ContentSha256::from_bytes(*raw.byte_integrity_sha256.as_bytes());
    if request
        .expected_content
        .is_some_and(|expected| expected != content)
    {
        return Err(EvidenceCatalogError::ContentChanged);
    }
    CatalogedMcap::new(
        request.evidence_id,
        request.locator.clone(),
        content,
        raw.file_bytes,
        request.privacy,
        channels,
        messages,
    )
    .map_err(map_catalog_error)
}

fn evidence_id(reference: &EvidenceReference) -> Result<EvidenceId, EvidenceCatalogError> {
    let bytes: [u8; 16] = reference
        .evidence_id
        .as_slice()
        .try_into()
        .map_err(|_| EvidenceCatalogError::InvalidReference)?;
    Ok(EvidenceId::new(bytes))
}

fn event_selection(reference: &EvidenceReference) -> Result<McapSelection, EvidenceCatalogError> {
    if reference.channel_or_topic.is_empty()
        || reference.region_2d.is_some()
        || reference.region_3d.is_some()
        || !reference.coordinate_frame.is_empty()
        || !reference.transcript_span.is_empty()
        || reference.metadata.is_some()
    {
        return Err(EvidenceCatalogError::InvalidReference);
    }
    let mut selection = match (&reference.start_time, &reference.end_time) {
        (None, None) => McapSelection::all_time(&reference.channel_or_topic),
        (Some(start), None) => McapSelection::at(&reference.channel_or_topic, timestamp_ns(start)?),
        (Some(start), Some(end)) => McapSelection::half_open(
            &reference.channel_or_topic,
            timestamp_ns(start)?,
            timestamp_ns(end)?,
        ),
        (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
    }
    .map_err(map_catalog_error)?;

    selection = match (reference.frame_start, reference.frame_end) {
        (None, None) => selection,
        (Some(start), None) => selection
            .with_channel_message_range(
                start,
                start
                    .checked_add(1)
                    .ok_or(EvidenceCatalogError::InvalidReference)?,
            )
            .map_err(map_catalog_error)?,
        (Some(start), Some(end)) => selection
            .with_channel_message_range(start, end)
            .map_err(map_catalog_error)?,
        (None, Some(_)) => return Err(EvidenceCatalogError::InvalidReference),
    };
    Ok(selection)
}

fn timestamp_ns(timestamp: &prost_types::Timestamp) -> Result<u64, EvidenceCatalogError> {
    if timestamp.seconds < 0 || !(0..1_000_000_000).contains(&timestamp.nanos) {
        return Err(EvidenceCatalogError::InvalidReference);
    }
    u64::try_from(timestamp.seconds)
        .ok()
        .and_then(|seconds| seconds.checked_mul(1_000_000_000))
        .and_then(|whole| {
            u64::try_from(timestamp.nanos)
                .ok()
                .and_then(|nanos| whole.checked_add(nanos))
        })
        .ok_or(EvidenceCatalogError::InvalidReference)
}

fn map_catalog_error(error: CatalogError) -> EvidenceCatalogError {
    match error {
        CatalogError::InvalidChannel | CatalogError::InvalidCatalog => {
            EvidenceCatalogError::Corrupt
        }
        CatalogError::InvalidSelection | CatalogError::ReferenceMismatch => {
            EvidenceCatalogError::InvalidReference
        }
        CatalogError::SelectionEmpty => EvidenceCatalogError::SelectionEmpty,
        CatalogError::SelectionAmbiguous => EvidenceCatalogError::SelectionAmbiguous,
        CatalogError::ContentChanged => EvidenceCatalogError::ContentChanged,
    }
}

fn verify_expected_object(
    expected: ExpectedMcapObject,
    raw: &RawMcapIndex,
) -> Result<(), EvidenceCatalogError> {
    let observed = ContentSha256::from_bytes(*raw.byte_integrity_sha256.as_bytes());
    if observed != expected.content()
        || expected
            .file_bytes()
            .is_some_and(|bytes| bytes != raw.file_bytes)
    {
        return Err(EvidenceCatalogError::ContentChanged);
    }
    Ok(())
}

fn map_index_error(error: &IndexError) -> EvidenceCatalogError {
    match error {
        IndexError::Path(PathErrorKind::Missing | PathErrorKind::Unavailable) => {
            EvidenceCatalogError::NotFound
        }
        IndexError::HashMismatch | IndexError::SizeMismatch => EvidenceCatalogError::ContentChanged,
        IndexError::LimitExceeded(
            LimitKind::FileBytes
            | LimitKind::RecordBytes
            | LimitKind::Chunks
            | LimitKind::DecodedChunkBytes
            | LimitKind::TotalDecodedChunkBytes
            | LimitKind::SchemaRecords
            | LimitKind::SchemaBytes
            | LimitKind::ChannelRecords
            | LimitKind::MessageRecords
            | LimitKind::MessageBytes
            | LimitKind::MetadataRecords
            | LimitKind::MetadataBytes
            | LimitKind::StringBytes
            | LimitKind::AttachmentRecords,
        ) => EvidenceCatalogError::LimitExceeded,
        IndexError::ReadFailed | IndexError::SourceChanged => {
            EvidenceCatalogError::StorageUnavailable
        }
        IndexError::Path(_) | IndexError::Corrupt(_) | IndexError::DuplicateDefinition(_) => {
            EvidenceCatalogError::Corrupt
        }
        IndexError::UnsupportedCompression | IndexError::UnsupportedPlatform => {
            EvidenceCatalogError::UnsupportedSource
        }
    }
}

#[cfg(test)]
#[test]
fn size_mismatch_maps_to_content_changed() {
    assert_eq!(
        map_index_error(&IndexError::SizeMismatch),
        EvidenceCatalogError::ContentChanged
    );
}
