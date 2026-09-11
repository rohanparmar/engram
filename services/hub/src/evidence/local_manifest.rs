//! Strict local evidence manifest composition for Hub startup.

#[cfg(test)]
#[path = "local_manifest_read_tests.rs"]
mod read_tests;

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use engram_append::append::TrustedEventScope;
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_mcap_adapter::{IndexLimits, RawMcapIndex};
use serde::Deserialize;
use uuid::Uuid;

use super::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalogError, EvidenceOperation,
    ExpectedMcapObject, IndexMcap, LocalMcapSource, LocalSiteMcapCatalog, McapIndexSource,
    ReadCapability, SiteMcapCatalog,
};

const MANIFEST_PROFILE: &str = "engram.local-evidence-catalog/v0";
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
const MAX_MANIFEST_FILE_BYTES: u64 = 1024 * 1024;
const MAX_MANIFEST_ENTRIES: usize = 4_096;

/// Stable, value-free failure while composing a local evidence catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalEvidenceManifestError {
    /// The configured manifest path is not an absolute regular-file path.
    InvalidManifestPath,
    /// The manifest could not be opened or read.
    ManifestUnavailable,
    /// The manifest bytes or one of its declared authorities are invalid.
    InvalidManifest,
    /// Catalog composition or startup indexing failed.
    Catalog(EvidenceCatalogError),
}

impl Display for LocalEvidenceManifestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidManifestPath => "local evidence manifest path is invalid",
            Self::ManifestUnavailable => "local evidence manifest is unavailable",
            Self::InvalidManifest => "local evidence manifest is invalid",
            Self::Catalog(_) => "local evidence catalog startup failed",
        })
    }
}

impl Error for LocalEvidenceManifestError {}

impl From<EvidenceCatalogError> for LocalEvidenceManifestError {
    fn from(error: EvidenceCatalogError) -> Self {
        Self::Catalog(error)
    }
}

/// Manifest-owned allowlist for exact local evidence identities and locators.
#[derive(Clone)]
pub struct LocalManifestEvidencePolicy {
    context: EvidenceAccessContext,
    entries: HashMap<EvidenceId, AuthorizedEntry>,
    read_only: bool,
}

/// Manifest-owned allowlist shared by local and presigned site composition.
pub type ManifestEvidencePolicy = LocalManifestEvidencePolicy;

#[derive(Clone, Eq, PartialEq)]
struct AuthorizedEntry {
    locator: StableLocator,
    privacy: PrivacyClass,
}

impl LocalManifestEvidencePolicy {
    pub(super) fn single(
        context: EvidenceAccessContext,
        evidence_id: EvidenceId,
        locator: StableLocator,
        privacy: PrivacyClass,
    ) -> Self {
        Self {
            context,
            entries: HashMap::from([(evidence_id, AuthorizedEntry { locator, privacy })]),
            read_only: false,
        }
    }
}

impl EvidenceAccessPolicy for LocalManifestEvidencePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        (!self.read_only || operation != EvidenceOperation::Index)
            && context == &self.context
            && self.entries.contains_key(&evidence_id)
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|entry| entry.privacy == privacy)
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|entry| &entry.locator == locator)
    }
}

/// Loads one bounded server-owned manifest and indexes every declared MCAP.
///
/// The manifest scope must exactly match the authenticated Hub scope. The
/// returned catalog is available only after every entry has been durably
/// indexed under the manifest's exact evidence ID, root ID, relative path,
/// content digest, and privacy class.
///
/// # Errors
///
/// Rejects invalid or unavailable manifest input, scope mismatches, invalid
/// local authorities, non-local database configuration, and any startup index
/// failure.
pub async fn load_local_site_mcap_catalog(
    database_url: &str,
    scope: &TrustedEventScope,
    manifest_path: &Path,
    evidence_root: &Path,
    limits: IndexLimits,
) -> Result<LocalSiteMcapCatalog<LocalManifestEvidencePolicy>, LocalEvidenceManifestError> {
    let manifest = read_manifest(manifest_path)?;
    let context = manifest_context(&manifest, scope)?;
    let (policy, requests) = manifest_entries(&manifest, &context)?;
    let catalog = LocalSiteMcapCatalog::new(
        database_url,
        context,
        &manifest.root_id,
        evidence_root,
        limits,
        policy,
    )?;
    for request in &requests {
        catalog.index_mcap(request).await?;
    }
    Ok(catalog)
}

/// Local source restricted to the exact content declared by a retained manifest.
/// The ordinary source still verifies the actual file bytes and cataloged size.
#[derive(Clone)]
pub struct ManifestMcapSource {
    source: LocalMcapSource,
    content: HashMap<StableLocator, ContentSha256>,
}

impl McapIndexSource for ManifestMcapSource {
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        if self.content.get(locator) != Some(&expected.content()) {
            return Err(EvidenceCatalogError::ContentChanged);
        }
        self.source.index(locator, capability, expected).await
    }
}

/// Opens a read-only catalog over already indexed evidence, without startup I/O.
///
/// The caller supplies exact bytes from its trusted pinned installation. This
/// constructor neither indexes evidence nor proves any catalog entry exists.
/// Every read still reopens the canonical entry and original bytes; a missing
/// entry or a digest differing from this manifest fails closed. Index requests
/// are denied before database access. Reads require an exact existing Event
/// reference binding instead of creating or repairing one.
///
/// # Errors
/// Rejects invalid closed manifest bytes, scope mismatch, conflicting content
/// for one locator, invalid local roots, or a non-local database endpoint.
pub fn open_existing_local_site_mcap_catalog(
    database_url: &str,
    context: &EvidenceAccessContext,
    manifest_bytes: &[u8],
    evidence_root: &Path,
    limits: IndexLimits,
) -> Result<
    SiteMcapCatalog<ManifestMcapSource, LocalManifestEvidencePolicy>,
    LocalEvidenceManifestError,
> {
    let manifest = decode_manifest(manifest_bytes)?;
    let installed = manifest_evidence_context(&manifest)?;
    if &installed != context {
        return Err(EvidenceCatalogError::ScopeMismatch.into());
    }
    let (mut policy, requests) = manifest_entries(&manifest, &installed)?;
    policy.read_only = true;
    let mut pinned_digests = HashMap::new();
    for request in requests {
        let expected = request
            .expected_content
            .ok_or(LocalEvidenceManifestError::InvalidManifest)?;
        if pinned_digests
            .insert(request.locator, expected)
            .is_some_and(|old| old != expected)
        {
            return Err(LocalEvidenceManifestError::InvalidManifest);
        }
    }
    let source = ManifestMcapSource {
        source: LocalMcapSource::new(&manifest.root_id, evidence_root, limits)?,
        content: pinned_digests,
    };
    SiteMcapCatalog::with_source(
        database_url,
        installed,
        source,
        ReadCapability::CatalogLocator,
        policy,
    )
    .map(SiteMcapCatalog::into_read_only)
    .map_err(Into::into)
}

fn read_manifest(path: &Path) -> Result<LocalCatalogManifest, LocalEvidenceManifestError> {
    if !path.is_absolute() {
        return Err(LocalEvidenceManifestError::InvalidManifestPath);
    }
    let metadata =
        fs::symlink_metadata(path).map_err(|_| LocalEvidenceManifestError::ManifestUnavailable)?;
    if !metadata.file_type().is_file() {
        return Err(LocalEvidenceManifestError::InvalidManifestPath);
    }
    if metadata.len() > MAX_MANIFEST_FILE_BYTES {
        return Err(LocalEvidenceManifestError::InvalidManifest);
    }

    let file = File::open(path).map_err(|_| LocalEvidenceManifestError::ManifestUnavailable)?;
    let mut bytes = Vec::with_capacity(MAX_MANIFEST_BYTES);
    file.take(MAX_MANIFEST_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| LocalEvidenceManifestError::ManifestUnavailable)?;
    decode_manifest(&bytes)
}

fn decode_manifest(bytes: &[u8]) -> Result<LocalCatalogManifest, LocalEvidenceManifestError> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(LocalEvidenceManifestError::InvalidManifest);
    }
    let manifest: LocalCatalogManifest =
        serde_json::from_slice(bytes).map_err(|_| LocalEvidenceManifestError::InvalidManifest)?;
    if manifest.profile != MANIFEST_PROFILE
        || manifest.entries.is_empty()
        || manifest.entries.len() > MAX_MANIFEST_ENTRIES
    {
        return Err(LocalEvidenceManifestError::InvalidManifest);
    }
    Ok(manifest)
}

fn manifest_context(
    manifest: &LocalCatalogManifest,
    scope: &TrustedEventScope,
) -> Result<EvidenceAccessContext, LocalEvidenceManifestError> {
    let context = manifest_evidence_context(manifest)?;
    if context.tenant_id() != scope.tenant_id().as_bytes()
        || context.site_id() != scope.site_id().as_bytes()
        || context.actor_id() != scope.principal_id().as_bytes()
        || context.purpose() != scope.purpose()
    {
        return Err(EvidenceCatalogError::ScopeMismatch.into());
    }
    Ok(context)
}

fn manifest_evidence_context(
    manifest: &LocalCatalogManifest,
) -> Result<EvidenceAccessContext, LocalEvidenceManifestError> {
    let tenant_id = parse_uuid(&manifest.tenant_id)?;
    let site_id = parse_uuid(&manifest.site_id)?;
    let principal_id = parse_uuid(&manifest.principal_id)?;
    EvidenceAccessContext::new(
        *tenant_id.as_bytes(),
        *site_id.as_bytes(),
        *principal_id.as_bytes(),
        &manifest.purpose,
    )
    .map_err(Into::into)
}

fn manifest_entries(
    manifest: &LocalCatalogManifest,
    context: &EvidenceAccessContext,
) -> Result<(LocalManifestEvidencePolicy, Vec<IndexMcap>), LocalEvidenceManifestError> {
    let mut entries = HashMap::with_capacity(manifest.entries.len());
    let mut requests = Vec::with_capacity(manifest.entries.len());
    for entry in &manifest.entries {
        let evidence_id = EvidenceId::new(*parse_uuid(&entry.evidence_id)?.as_bytes());
        let locator = StableLocator::Local(
            LocalLocator::new(&manifest.root_id, &entry.relative_path)
                .map_err(|_| LocalEvidenceManifestError::InvalidManifest)?,
        );
        let expected_content = parse_digest(&entry.content_sha256)?;
        let privacy = parse_privacy(&entry.privacy_class)?;
        if entries
            .insert(
                evidence_id,
                AuthorizedEntry {
                    locator: locator.clone(),
                    privacy,
                },
            )
            .is_some()
        {
            return Err(LocalEvidenceManifestError::InvalidManifest);
        }
        requests.push(IndexMcap {
            evidence_id,
            locator,
            expected_content: Some(expected_content),
            privacy,
        });
    }
    Ok((
        LocalManifestEvidencePolicy {
            context: context.clone(),
            entries,
            read_only: false,
        },
        requests,
    ))
}

fn parse_uuid(value: &str) -> Result<Uuid, LocalEvidenceManifestError> {
    Uuid::parse_str(value).map_err(|_| LocalEvidenceManifestError::InvalidManifest)
}

fn parse_digest(value: &str) -> Result<ContentSha256, LocalEvidenceManifestError> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(LocalEvidenceManifestError::InvalidManifest);
    }
    let mut bytes = [0_u8; 32];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let pair =
            std::str::from_utf8(pair).map_err(|_| LocalEvidenceManifestError::InvalidManifest)?;
        bytes[index] = u8::from_str_radix(pair, 16)
            .map_err(|_| LocalEvidenceManifestError::InvalidManifest)?;
    }
    Ok(ContentSha256::from_bytes(bytes))
}

fn parse_privacy(value: &str) -> Result<PrivacyClass, LocalEvidenceManifestError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(LocalEvidenceManifestError::InvalidManifest),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalCatalogManifest {
    profile: String,
    root_id: String,
    tenant_id: String,
    site_id: String,
    principal_id: String,
    purpose: String,
    entries: Vec<LocalCatalogEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LocalCatalogEntry {
    evidence_id: String,
    relative_path: String,
    content_sha256: String,
    privacy_class: String,
}
