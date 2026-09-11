use std::fs;
use std::path::{Path, PathBuf};

use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::append::TrustedEventScope;
use engram_hub::evidence::{
    load_local_site_mcap_catalog, open_existing_local_site_mcap_catalog, EvidenceAccessContext,
    EvidenceCatalogError, IndexMcap, LocalEvidenceManifestError,
};
use engram_mcap_adapter::IndexLimits;
use uuid::Uuid;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-000000000022";

#[tokio::test]
async fn existing_catalog_refuses_index_before_database_connection() {
    let fixture = TempDirectory::new();
    let context = EvidenceAccessContext::new(
        uuid(TENANT_ID).into_bytes(),
        uuid(SITE_ID).into_bytes(),
        uuid(PRINCIPAL_ID).into_bytes(),
        "fixture",
    )
    .unwrap();
    let catalog = open_existing_local_site_mcap_catalog(
        "postgresql://127.0.0.1:1/unused",
        &context,
        valid_manifest().as_bytes(),
        fixture.path(),
        limits(),
    )
    .unwrap();
    let result = catalog
        .index_mcap(&IndexMcap {
            evidence_id: EvidenceId::new(uuid(EVIDENCE_ID).into_bytes()),
            locator: StableLocator::Local(
                LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
            ),
            expected_content: Some(ContentSha256::from_bytes([1; 32])),
            privacy: PrivacyClass::SensitivePersonal,
        })
        .await;
    assert!(matches!(result, Err(EvidenceCatalogError::PolicyDenied)));
}

#[test]
fn existing_catalog_constructor_never_indexes_and_requires_exact_manifest_scope() {
    let fixture = TempDirectory::new();
    let context = EvidenceAccessContext::new(
        uuid(TENANT_ID).into_bytes(),
        uuid(SITE_ID).into_bytes(),
        uuid(PRINCIPAL_ID).into_bytes(),
        "fixture",
    )
    .unwrap();
    // The database is unreachable and the MCAP file is absent: construction
    // must neither index files nor manufacture missing catalog rows.
    assert!(open_existing_local_site_mcap_catalog(
        "postgresql://127.0.0.1:1/unused",
        &context,
        valid_manifest().as_bytes(),
        fixture.path(),
        limits(),
    )
    .is_ok());
    for invalid in [
        valid_manifest().replace("\"entries\":", "\"unexpected\":true,\"entries\":"),
        valid_manifest().replace("]}", &format!(",{}]}}", valid_entry())),
        " ".repeat(1_048_577),
    ] {
        assert_eq!(
            open_existing_local_site_mcap_catalog(
                "postgresql://127.0.0.1:1/unused",
                &context,
                invalid.as_bytes(),
                fixture.path(),
                limits(),
            )
            .manifest_error(),
            LocalEvidenceManifestError::InvalidManifest
        );
    }
    assert_eq!(
        open_existing_local_site_mcap_catalog(
            "postgresql://127.0.0.1:1/unused",
            &context,
            valid_manifest().replace(SITE_ID, ROBOT_ID).as_bytes(),
            fixture.path(),
            limits(),
        )
        .manifest_error(),
        LocalEvidenceManifestError::Catalog(EvidenceCatalogError::ScopeMismatch)
    );
}

struct TempDirectory(PathBuf);

impl TempDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "engram-hub-local-evidence-manifest-{}",
            Uuid::now_v7()
        ));
        fs::create_dir(&path).expect("temporary directory is created");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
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

#[tokio::test]
async fn manifest_loader_distinguishes_path_and_read_failures_before_database_access() {
    let fixture = TempDirectory::new();
    assert_eq!(
        load_local_site_mcap_catalog(
            "postgresql://127.0.0.1:1/unused",
            &scope(),
            Path::new("relative-manifest.json"),
            fixture.path(),
            limits(),
        )
        .await
        .manifest_error(),
        LocalEvidenceManifestError::InvalidManifestPath
    );
    assert_eq!(
        load_local_site_mcap_catalog(
            "postgresql://127.0.0.1:1/unused",
            &scope(),
            &fixture.path().join("missing.json"),
            fixture.path(),
            limits(),
        )
        .await
        .manifest_error(),
        LocalEvidenceManifestError::ManifestUnavailable
    );
}

#[tokio::test]
async fn manifest_loader_rejects_unknown_fields_duplicates_and_scope_mismatch_before_database() {
    let fixture = TempDirectory::new();
    let unknown = fixture
        .write(&valid_manifest().replace("\"entries\":", "\"unexpected\":true,\"entries\":"));
    assert_eq!(
        load(&unknown, &fixture).await,
        LocalEvidenceManifestError::InvalidManifest
    );

    let duplicate =
        fixture.write(&valid_manifest().replace("]}", &format!(",{}]}}", valid_entry())));
    assert_eq!(
        load(&duplicate, &fixture).await,
        LocalEvidenceManifestError::InvalidManifest
    );

    let wrong_scope = fixture.write(&valid_manifest().replace(SITE_ID, ROBOT_ID));
    assert_eq!(
        load(&wrong_scope, &fixture).await,
        LocalEvidenceManifestError::Catalog(EvidenceCatalogError::ScopeMismatch)
    );
}

async fn load(path: &Path, fixture: &TempDirectory) -> LocalEvidenceManifestError {
    load_local_site_mcap_catalog(
        "postgresql://127.0.0.1:1/unused",
        &scope(),
        path,
        fixture.path(),
        limits(),
    )
    .await
    .manifest_error()
}

trait ManifestResultExt {
    fn manifest_error(self) -> LocalEvidenceManifestError;
}

impl<T> ManifestResultExt for Result<T, LocalEvidenceManifestError> {
    fn manifest_error(self) -> LocalEvidenceManifestError {
        match self {
            Ok(_) => panic!("invalid manifest must be rejected before catalog startup"),
            Err(error) => error,
        }
    }
}

fn valid_manifest() -> String {
    format!(
        "{{\"profile\":\"engram.local-evidence-catalog/v0\",\"rootId\":\"fixture-root\",\"tenantId\":\"{TENANT_ID}\",\"siteId\":\"{SITE_ID}\",\"principalId\":\"{PRINCIPAL_ID}\",\"purpose\":\"fixture\",\"entries\":[{}]}}",
        valid_entry()
    )
}

fn valid_entry() -> String {
    format!(
        "{{\"evidenceId\":\"{EVIDENCE_ID}\",\"relativePath\":\"synthetic-two-channel.mcap\",\"contentSha256\":\"24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187\",\"privacyClass\":\"SENSITIVE_PERSONAL\"}}"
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

fn limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}
