//! Strict presigned evidence manifest composition for Hub startup.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use engram_append::append::TrustedEventScope;
use engram_evidence::{
    ContentSha256, EvidenceId, PrivacyClass, S3CompatibleLocator, StableLocator,
};
use serde::Deserialize;
use uuid::Uuid;

use super::{
    EvidenceAccessContext, EvidenceCatalogError, IndexMcap, ManifestEvidencePolicy,
    PresignedGetSource, PresignedReadCapability, ReadCapability, SiteMcapCatalog,
};

const MANIFEST_PROFILE: &str = "engram.presigned-evidence-catalog/v0";
const MAX_MANIFEST_BYTES: usize = 1024 * 1024;
const MAX_MANIFEST_FILE_BYTES: u64 = 1024 * 1024;

/// Stable, value-free failure while composing a presigned evidence catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresignedEvidenceManifestError {
    /// The configured manifest path is not an absolute regular-file path.
    InvalidManifestPath,
    /// The manifest could not be opened or read.
    ManifestUnavailable,
    /// The manifest bytes or one of its stable authorities are invalid.
    InvalidManifest,
    /// Catalog composition or startup indexing failed.
    Catalog(EvidenceCatalogError),
}

impl Display for PresignedEvidenceManifestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidManifestPath => "presigned evidence manifest path is invalid",
            Self::ManifestUnavailable => "presigned evidence manifest is unavailable",
            Self::InvalidManifest => "presigned evidence manifest is invalid",
            Self::Catalog(_) => "presigned evidence catalog startup failed",
        })
    }
}

impl Error for PresignedEvidenceManifestError {}

impl From<EvidenceCatalogError> for PresignedEvidenceManifestError {
    fn from(error: EvidenceCatalogError) -> Self {
        Self::Catalog(error)
    }
}

struct ParsedPresignedManifest {
    context: EvidenceAccessContext,
    request: IndexMcap,
}

/// Loads one server-owned stable S3 manifest and indexes its exact MCAP object.
///
/// The transient presigned bearer is supplied separately and is never parsed
/// from, written to, or returned with the manifest-owned stable locator.
///
/// # Errors
///
/// Rejects invalid or unavailable manifest input, scope mismatches, non-HTTPS
/// stable endpoints, non-local database configuration, and startup failures.
pub async fn load_presigned_site_mcap_catalog(
    database_url: &str,
    scope: &TrustedEventScope,
    manifest_path: &Path,
    source: PresignedGetSource,
    capability: PresignedReadCapability,
) -> Result<
    SiteMcapCatalog<PresignedGetSource, ManifestEvidencePolicy>,
    PresignedEvidenceManifestError,
> {
    let parsed = read_presigned_manifest(manifest_path, scope)?;
    let policy = ManifestEvidencePolicy::single(
        parsed.context.clone(),
        parsed.request.evidence_id,
        parsed.request.locator.clone(),
        parsed.request.privacy,
    );
    let catalog = SiteMcapCatalog::with_source(
        database_url,
        parsed.context,
        source,
        ReadCapability::Presigned(capability),
        policy,
    )?;
    catalog.index_mcap(&parsed.request).await?;
    Ok(catalog)
}

fn read_presigned_manifest(
    path: &Path,
    scope: &TrustedEventScope,
) -> Result<ParsedPresignedManifest, PresignedEvidenceManifestError> {
    if !path.is_absolute() {
        return Err(PresignedEvidenceManifestError::InvalidManifestPath);
    }
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| PresignedEvidenceManifestError::ManifestUnavailable)?;
    if !metadata.file_type().is_file() {
        return Err(PresignedEvidenceManifestError::InvalidManifestPath);
    }
    if metadata.len() > MAX_MANIFEST_FILE_BYTES {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    }
    let file = File::open(path).map_err(|_| PresignedEvidenceManifestError::ManifestUnavailable)?;
    let mut bytes = Vec::with_capacity(MAX_MANIFEST_BYTES);
    file.take(MAX_MANIFEST_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| PresignedEvidenceManifestError::ManifestUnavailable)?;
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    }
    let manifest: PresignedCatalogManifest = serde_json::from_slice(&bytes)
        .map_err(|_| PresignedEvidenceManifestError::InvalidManifest)?;
    if manifest.profile != MANIFEST_PROFILE {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    }
    let [entry] = manifest.entries.as_slice() else {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    };
    let tenant_id = parse_uuid(&manifest.tenant_id)?;
    let site_id = parse_uuid(&manifest.site_id)?;
    let principal_id = parse_uuid(&manifest.principal_id)?;
    if tenant_id != scope.tenant_id()
        || site_id != scope.site_id()
        || principal_id != scope.principal_id()
        || manifest.purpose != scope.purpose()
    {
        return Err(EvidenceCatalogError::ScopeMismatch.into());
    }
    let context = EvidenceAccessContext::new(
        *tenant_id.as_bytes(),
        *site_id.as_bytes(),
        *principal_id.as_bytes(),
        &manifest.purpose,
    )
    .map_err(|_| PresignedEvidenceManifestError::InvalidManifest)?;
    let locator =
        S3CompatibleLocator::new(&entry.endpoint_origin, &entry.bucket, &entry.object_key)
            .map_err(|_| PresignedEvidenceManifestError::InvalidManifest)?;
    if !locator.endpoint_origin().starts_with("https://") {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    }
    Ok(ParsedPresignedManifest {
        context,
        request: IndexMcap {
            evidence_id: EvidenceId::new(*parse_uuid(&entry.evidence_id)?.as_bytes()),
            locator: StableLocator::S3Compatible(locator),
            expected_content: Some(parse_digest(&entry.content_sha256)?),
            privacy: parse_privacy(&entry.privacy_class)?,
        },
    })
}

fn parse_uuid(value: &str) -> Result<Uuid, PresignedEvidenceManifestError> {
    Uuid::parse_str(value).map_err(|_| PresignedEvidenceManifestError::InvalidManifest)
}

fn parse_digest(value: &str) -> Result<ContentSha256, PresignedEvidenceManifestError> {
    if value.len() != 64 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PresignedEvidenceManifestError::InvalidManifest);
    }
    let mut bytes = [0_u8; 32];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let pair = std::str::from_utf8(pair)
            .map_err(|_| PresignedEvidenceManifestError::InvalidManifest)?;
        bytes[index] = u8::from_str_radix(pair, 16)
            .map_err(|_| PresignedEvidenceManifestError::InvalidManifest)?;
    }
    Ok(ContentSha256::from_bytes(bytes))
}

fn parse_privacy(value: &str) -> Result<PrivacyClass, PresignedEvidenceManifestError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(PresignedEvidenceManifestError::InvalidManifest),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresignedCatalogManifest {
    profile: String,
    tenant_id: String,
    site_id: String,
    principal_id: String,
    purpose: String,
    entries: Vec<PresignedCatalogEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresignedCatalogEntry {
    evidence_id: String,
    endpoint_origin: String,
    bucket: String,
    object_key: String,
    content_sha256: String,
    privacy_class: String,
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use engram_evidence::{ContentSha256, EvidenceId, PrivacyClass, StableLocator};
    use uuid::Uuid;

    use super::*;

    const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
    const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
    const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
    const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
    const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000022";
    const CONTENT_SHA256: &str = "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187";

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "engram-hub-presigned-evidence-manifest-{}",
                Uuid::now_v7()
            ));
            fs::create_dir(&path).expect("temporary directory is created");
            Self(path)
        }

        fn write(&self, contents: &str) -> PathBuf {
            let path = self.0.join("manifest.json");
            fs::write(&path, contents).expect("manifest fixture is written");
            path
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn one_entry_manifest_loads_exact_stable_https_s3_authority() {
        let fixture = TempDirectory::new();
        let path = fixture.write(&valid_manifest());

        let parsed = read_presigned_manifest(&path, &scope()).expect("manifest is valid");

        assert_eq!(parsed.context.tenant_id(), uuid(TENANT_ID).as_bytes());
        assert_eq!(parsed.context.site_id(), uuid(SITE_ID).as_bytes());
        assert_eq!(parsed.context.actor_id(), uuid(PRINCIPAL_ID).as_bytes());
        assert_eq!(parsed.context.purpose(), "fixture");
        assert_eq!(
            parsed.request.evidence_id,
            EvidenceId::new(*uuid(EVIDENCE_ID).as_bytes())
        );
        assert_eq!(
            parsed.request.expected_content,
            Some(ContentSha256::from_bytes(digest_bytes()))
        );
        assert_eq!(parsed.request.privacy, PrivacyClass::SensitivePersonal);
        let StableLocator::S3Compatible(locator) = parsed.request.locator else {
            panic!("manifest locator must be S3-compatible");
        };
        assert_eq!(locator.endpoint_origin(), "https://objects.example.test");
        assert_eq!(locator.bucket(), "engram-site-evidence");
        assert_eq!(locator.object_key(), "robot-a/session-01.mcap");
    }

    #[test]
    fn manifest_requires_exactly_one_stable_locator() {
        let fixture = TempDirectory::new();
        let empty = fixture.write(&valid_manifest().replace(&valid_entry(), ""));
        assert_eq!(
            read_presigned_manifest(&empty, &scope()).err(),
            Some(PresignedEvidenceManifestError::InvalidManifest)
        );

        let duplicate_entry = valid_entry().replace(EVIDENCE_ID, ROBOT_ID);
        let path =
            fixture.write(&valid_manifest().replace("]}", &format!(",{duplicate_entry}]}}")));

        assert_eq!(
            read_presigned_manifest(&path, &scope()).err(),
            Some(PresignedEvidenceManifestError::InvalidManifest)
        );
    }

    #[test]
    fn manifest_rejects_non_https_endpoints_and_bearer_fields() {
        let fixture = TempDirectory::new();
        let http = fixture.write(&valid_manifest().replace(
            "https://objects.example.test",
            "http://objects.example.test",
        ));
        assert_eq!(
            read_presigned_manifest(&http, &scope()).err(),
            Some(PresignedEvidenceManifestError::InvalidManifest)
        );

        let bearer = fixture.write(&valid_manifest().replace(
            "\"contentSha256\":",
            "\"presignedUrl\":\"https://objects.example.test/engram-site-evidence/robot-a/session-01.mcap?X-Amz-Signature=secret\",\"contentSha256\":",
        ));
        let error = read_presigned_manifest(&bearer, &scope())
            .err()
            .expect("bearer fields are rejected");
        assert_eq!(error, PresignedEvidenceManifestError::InvalidManifest);
        assert!(!format!("{error:?} {error}").contains("secret"));
    }

    #[test]
    fn manifest_distinguishes_path_read_and_scope_failures() {
        let fixture = TempDirectory::new();
        assert_eq!(
            read_presigned_manifest(Path::new("relative.json"), &scope()).err(),
            Some(PresignedEvidenceManifestError::InvalidManifestPath)
        );
        assert_eq!(
            read_presigned_manifest(&fixture.0.join("missing.json"), &scope()).err(),
            Some(PresignedEvidenceManifestError::ManifestUnavailable)
        );

        let wrong_scope = fixture.write(&valid_manifest().replace(SITE_ID, ROBOT_ID));
        assert_eq!(
            read_presigned_manifest(&wrong_scope, &scope()).err(),
            Some(PresignedEvidenceManifestError::Catalog(
                EvidenceCatalogError::ScopeMismatch
            ))
        );
    }

    fn valid_manifest() -> String {
        format!(
            "{{\"profile\":\"engram.presigned-evidence-catalog/v0\",\"tenantId\":\"{TENANT_ID}\",\"siteId\":\"{SITE_ID}\",\"principalId\":\"{PRINCIPAL_ID}\",\"purpose\":\"fixture\",\"entries\":[{}]}}",
            valid_entry()
        )
    }

    fn valid_entry() -> String {
        format!(
            "{{\"evidenceId\":\"{EVIDENCE_ID}\",\"endpointOrigin\":\"https://objects.example.test\",\"bucket\":\"engram-site-evidence\",\"objectKey\":\"robot-a/session-01.mcap\",\"contentSha256\":\"{CONTENT_SHA256}\",\"privacyClass\":\"SENSITIVE_PERSONAL\"}}"
        )
    }

    fn scope() -> TrustedEventScope {
        TrustedEventScope::new(
            uuid(TENANT_ID),
            uuid(SITE_ID),
            uuid(PRINCIPAL_ID),
            uuid(ROBOT_ID),
            "fixture",
        )
        .expect("fixed trusted scope is valid")
    }

    fn uuid(value: &str) -> Uuid {
        Uuid::parse_str(value).expect("fixed UUID is valid")
    }

    fn digest_bytes() -> [u8; 32] {
        let mut bytes = [0_u8; 32];
        for (index, pair) in CONTENT_SHA256.as_bytes().chunks_exact(2).enumerate() {
            let pair = std::str::from_utf8(pair).expect("fixed digest is ASCII");
            bytes[index] = u8::from_str_radix(pair, 16).expect("fixed digest is hexadecimal");
        }
        bytes
    }
}
