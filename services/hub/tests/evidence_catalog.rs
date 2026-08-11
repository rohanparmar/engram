use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use engram_core::proto::{EventEnvelope, EvidenceReference};
use engram_evidence::{
    ContentSha256, EvidenceId, LocalLocator, PrivacyClass, S3CompatibleLocator, StableLocator,
};
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceCatalog, EvidenceCatalogError,
    EvidenceOperation, ExpectedMcapObject, InMemoryMcapCatalogStore, IndexMcap, LocalMcapSource,
    McapIndexSource, PresignedReadCapability, ReadCapability,
};
use engram_mcap_adapter::{index_file, AdapterByteSha256, RawMcapIndex};
use prost::Message;
use prost_types::Timestamp;

const EVIDENCE_ID: [u8; 16] = [
    0x01, 0x92, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42,
];
const TENANT_ID: [u8; 16] = [0x11; 16];
const SITE_ID: [u8; 16] = [0x22; 16];
const OTHER_SITE_ID: [u8; 16] = [0x23; 16];
const ACTOR_ID: [u8; 16] = [0x33; 16];
const EVENT_ID: [u8; 16] = [0x44; 16];
const MATCH_TIME: u64 = 1_700_000_000_000_000_101;

type ObservedRemoteReads = Arc<Mutex<Vec<ObservedRemoteRead>>>;

#[derive(Debug, Eq, PartialEq)]
struct ObservedRemoteRead {
    marker: &'static str,
    expected_file_bytes: Option<u64>,
}

#[test]
fn presigned_capability_rejects_malformed_absolute_https_uris() {
    let valid = "https://objects.site.example/bucket/key%2Fpart?signature=opaque%2Bvalue";
    assert!(PresignedReadCapability::new(valid, 1_800_000_000).is_ok());

    for (case_index, invalid) in [
        "https://",
        "https://?signature=value",
        "https:///bucket/key?signature=value",
        "http://objects.site.example/bucket/key?signature=value",
        "bucket/key?signature=value",
        "https://objects.site.example/bucket/key",
        "https://objects.site.example/bucket/key?",
        "https://user:password@objects.site.example/bucket/key?signature=value",
        "https://objects%2esite.example/bucket/key?signature=value",
        "https://objects.site.example:invalid/bucket/key?signature=value",
        "https://objects.site.example:65536/bucket/key?signature=value",
        "https://objects.site.example:/bucket/key?signature=value",
        "https://objects.site.example/bucket/key?signature=value#secret",
        "https://objects.site.example/bucket key?signature=value",
        "https://objects.site.example/bucket/key?signature=control\n",
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            PresignedReadCapability::new(invalid, 1_800_000_000),
            Err(EvidenceCatalogError::InvalidCapability),
            "accepted invalid presigned URI case {case_index}"
        );
    }

    let over_budget = format!(
        "https://objects.site.example/{}?signature=value",
        "k".repeat(8_192)
    );
    assert_eq!(
        PresignedReadCapability::new(&over_budget, 1_800_000_000),
        Err(EvidenceCatalogError::InvalidCapability)
    );
}

#[test]
fn presigned_capability_binds_the_exact_https_authority_and_preserves_uri_bytes() {
    let request_uri = "https://objects.site.example:9443/not-canonical/%2Fkey?z=2&signature=a%2Bb";
    let capability = PresignedReadCapability::new(request_uri, 1_800_000_000).unwrap();
    let locator = StableLocator::S3Compatible(
        S3CompatibleLocator::new(
            "https://objects.site.example:9443",
            "robot-evidence",
            "canonical/key.mcap",
        )
        .unwrap(),
    );

    let validated = capability
        .validate_for_s3_get_at(&locator, 1_799_999_999)
        .unwrap();
    assert_eq!(
        validated.request_uri_at(1_799_999_999).unwrap(),
        request_uri
    );

    for rejected_locator in [
        StableLocator::Local(LocalLocator::new("fixture-root", "evidence.mcap").unwrap()),
        StableLocator::S3Compatible(
            S3CompatibleLocator::new(
                "http://objects.site.example:9443",
                "robot-evidence",
                "canonical/key.mcap",
            )
            .unwrap(),
        ),
        StableLocator::S3Compatible(
            S3CompatibleLocator::new(
                "https://other.site.example:9443",
                "robot-evidence",
                "canonical/key.mcap",
            )
            .unwrap(),
        ),
        StableLocator::S3Compatible(
            S3CompatibleLocator::new(
                "https://objects.site.example",
                "robot-evidence",
                "canonical/key.mcap",
            )
            .unwrap(),
        ),
    ] {
        assert_eq!(
            capability.validate_for_s3_get_at(&rejected_locator, 1_799_999_999),
            Err(EvidenceCatalogError::InvalidCapability)
        );
    }
}

#[test]
fn presigned_capability_expires_at_the_injected_clock_boundary() {
    let capability = PresignedReadCapability::new(
        "https://objects.site.example/bucket/key?signature=secret",
        1_800_000_000,
    )
    .unwrap();
    let locator = StableLocator::S3Compatible(
        S3CompatibleLocator::new("https://objects.site.example", "bucket", "key").unwrap(),
    );

    assert!(capability
        .validate_for_s3_get_at(&locator, 1_799_999_999)
        .is_ok());
    let preflight = capability
        .validate_for_s3_get_at(&locator, 1_799_999_999)
        .unwrap();
    assert_eq!(
        preflight.request_uri_at(1_800_000_000),
        Err(EvidenceCatalogError::InvalidCapability)
    );
    for now in [1_800_000_000, 1_800_000_001] {
        assert_eq!(
            capability.validate_for_s3_get_at(&locator, now),
            Err(EvidenceCatalogError::InvalidCapability)
        );
    }
}

#[test]
fn presigned_capability_diagnostics_redact_host_path_and_query() {
    let request_uri =
        "https://private-origin.example/person/alice/session.mcap?signature=secret-token";
    let capability = PresignedReadCapability::new(request_uri, 1_800_000_000).unwrap();
    let locator = StableLocator::S3Compatible(
        S3CompatibleLocator::new("https://private-origin.example", "bucket", "key").unwrap(),
    );
    let validated = capability
        .validate_for_s3_get_at(&locator, 1_799_999_999)
        .unwrap();

    for rendered in [
        format!("{capability:?}"),
        format!("{:?}", ReadCapability::Presigned(capability.clone())),
        format!("{validated:?}"),
    ] {
        for secret in ["private-origin", "alice", "session.mcap", "secret-token"] {
            assert!(!rendered.contains(secret));
        }
    }

    let rejected = PresignedReadCapability::new(
        "https://user:password@private-origin.example/key?signature=secret-token",
        1_800_000_000,
    )
    .unwrap_err();
    let rendered = format!("{rejected:?} {rejected}");
    assert!(!rendered.contains("password"));
    assert!(!rendered.contains("private-origin"));
    assert!(!rendered.contains("secret-token"));
}

#[tokio::test]
async fn local_catalog_indexes_links_and_reopens_an_exact_signed_event_reference() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };

    let first = catalog
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();
    assert!(!first.replayed());
    assert_eq!(first.channel_count(), 2);
    assert_eq!(first.message_count(), 4);
    let replay = catalog
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();
    assert!(replay.replayed());
    assert_eq!(replay.content(), first.content());

    let opened = catalog
        .open_event_reference(
            &access_context(),
            &fixture_event_wire(),
            &fixture_event(),
            0,
            &ReadCapability::CatalogLocator,
        )
        .await
        .unwrap();
    assert_eq!(opened.evidence_id(), EvidenceId::new(EVIDENCE_ID));
    assert_eq!(opened.messages().len(), 2);
    assert_eq!(opened.messages()[0].message_order(), 0);
    assert_eq!(opened.messages()[1].message_order(), 2);
    assert_eq!(opened.topic(), "/camera/front/raw");
}

#[tokio::test]
async fn a_wrong_declared_content_hash_never_publishes_a_catalog() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(ContentSha256::digest(b"wrong")),
        privacy: PrivacyClass::SensitivePersonal,
    };

    assert_eq!(
        catalog
            .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
            .await,
        Err(EvidenceCatalogError::ContentChanged)
    );
    assert_eq!(
        catalog
            .open_event_reference(
                &access_context(),
                &fixture_event_wire(),
                &fixture_event(),
                0,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::NotFound)
    );
}

#[tokio::test]
async fn local_source_rejects_an_authoritative_size_mismatch() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let fixture_path = fixture_root.join("synthetic-two-channel.mcap");
    let actual_file_bytes = std::fs::metadata(fixture_path).unwrap().len();
    let source = LocalMcapSource::new("fixture-root", &fixture_root, fixture_limits()).unwrap();
    let locator = StableLocator::Local(
        LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
    );
    let expected = ExpectedMcapObject::new(fixture_digest(), Some(actual_file_bytes - 1));

    assert_eq!(
        source
            .index(&locator, &ReadCapability::CatalogLocator, expected)
            .await,
        Err(EvidenceCatalogError::ContentChanged)
    );
}

#[tokio::test]
async fn a_source_cannot_bypass_authoritative_content_or_size_on_replay() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let raw = index_file(
        &fixture_root,
        Path::new("synthetic-two-channel.mcap"),
        Some(AdapterByteSha256::from_bytes(*fixture_digest().as_bytes())),
        &fixture_limits(),
    )
    .unwrap();

    for mutation in [ReplayMutation::Content, ReplayMutation::FileBytes] {
        let source = MutatingReplaySource {
            raw: raw.clone(),
            reads: AtomicUsize::new(0),
            mutation,
        };
        let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
        let mut request = IndexMcap {
            evidence_id: EvidenceId::new(EVIDENCE_ID),
            locator: StableLocator::Local(
                LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
            ),
            expected_content: Some(fixture_digest()),
            privacy: PrivacyClass::SensitivePersonal,
        };
        catalog
            .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
            .await
            .unwrap();

        request.expected_content = None;
        assert_eq!(
            catalog
                .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
                .await,
            Err(EvidenceCatalogError::ContentChanged)
        );
    }
}

#[derive(Clone, Copy)]
enum ReplayMutation {
    Content,
    FileBytes,
}

struct MutatingReplaySource {
    raw: RawMcapIndex,
    reads: AtomicUsize,
    mutation: ReplayMutation,
}

impl McapIndexSource for MutatingReplaySource {
    #[allow(
        clippy::unused_async,
        reason = "deterministic fake matches the source port"
    )]
    async fn index(
        &self,
        _locator: &StableLocator,
        _capability: &ReadCapability,
        _expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        let mut raw = self.raw.clone();
        if self.reads.fetch_add(1, Ordering::Relaxed) > 0 {
            match self.mutation {
                ReplayMutation::Content => {
                    raw.byte_integrity_sha256 = AdapterByteSha256::from_bytes([0x44; 32]);
                }
                ReplayMutation::FileBytes => raw.file_bytes += 1,
            }
        }
        Ok(raw)
    }
}

#[tokio::test]
async fn s3_identity_and_presigned_read_authority_remain_separate() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let raw = index_file(
        &fixture_root,
        Path::new("synthetic-two-channel.mcap"),
        Some(AdapterByteSha256::from_bytes(*fixture_digest().as_bytes())),
        &fixture_limits(),
    )
    .unwrap();
    let expected_file_bytes = raw.file_bytes;
    let observed = Arc::new(Mutex::new(Vec::new()));
    let source = PresignedFixtureSource {
        raw,
        observed: observed.clone(),
    };
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::S3Compatible(
            S3CompatibleLocator::new(
                "https://objects.site.example",
                "robot-evidence",
                "sessions/synthetic-two-channel.mcap",
            )
            .unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };
    let first_capability = PresignedReadCapability::new(
        "https://objects.site.example/robot-evidence/sessions/synthetic-two-channel.mcap?X-Amz-Signature=first-secret",
        1_800_000_000,
    )
    .unwrap();
    assert!(!format!("{first_capability:?}").contains("first-secret"));
    catalog
        .index_mcap(
            &access_context(),
            &request,
            &ReadCapability::Presigned(first_capability.clone()),
        )
        .await
        .unwrap();

    let second_capability = PresignedReadCapability::new(
        "https://objects.site.example/robot-evidence/sessions/synthetic-two-channel.mcap?X-Amz-Signature=second-secret",
        1_800_000_100,
    )
    .unwrap();
    let opened = catalog
        .open_event_reference(
            &access_context(),
            &fixture_event_wire(),
            &fixture_event(),
            0,
            &ReadCapability::Presigned(second_capability),
        )
        .await
        .unwrap();
    assert_eq!(opened.content(), fixture_digest());
    assert!(matches!(opened.locator(), StableLocator::S3Compatible(_)));

    let observed = observed.lock().unwrap();
    assert_eq!(
        observed.as_slice(),
        [
            ObservedRemoteRead {
                marker: "first-secret",
                expected_file_bytes: None,
            },
            ObservedRemoteRead {
                marker: "second-secret",
                expected_file_bytes: Some(expected_file_bytes),
            },
        ]
    );
}

struct PresignedFixtureSource {
    raw: RawMcapIndex,
    observed: ObservedRemoteReads,
}

impl McapIndexSource for PresignedFixtureSource {
    #[allow(
        clippy::unused_async,
        reason = "deterministic fake matches the source port"
    )]
    async fn index(
        &self,
        locator: &StableLocator,
        capability: &ReadCapability,
        expected: ExpectedMcapObject,
    ) -> Result<RawMcapIndex, EvidenceCatalogError> {
        if !matches!(locator, StableLocator::S3Compatible(_)) {
            return Err(EvidenceCatalogError::InvalidSource);
        }
        let ReadCapability::Presigned(capability) = capability else {
            return Err(EvidenceCatalogError::InvalidCapability);
        };
        let validated = capability.validate_for_s3_get_at(locator, 1_700_000_000)?;
        let request_uri = validated.request_uri_at(1_700_000_000)?;
        let marker = if request_uri.contains("first-secret") {
            "first-secret"
        } else if request_uri.contains("second-secret") {
            "second-secret"
        } else {
            return Err(EvidenceCatalogError::InvalidCapability);
        };
        if expected.content() != fixture_digest() {
            return Err(EvidenceCatalogError::ContentChanged);
        }
        self.observed.lock().unwrap().push(ObservedRemoteRead {
            marker,
            expected_file_bytes: expected.file_bytes(),
        });
        Ok(self.raw.clone())
    }
}

#[tokio::test]
async fn an_event_cannot_reconstruct_or_broaden_a_missing_catalog_reference() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);

    assert_eq!(
        catalog
            .open_event_reference(
                &access_context(),
                &fixture_event_wire(),
                &fixture_event(),
                0,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::NotFound)
    );
    assert_eq!(
        catalog
            .open_event_reference(
                &access_context(),
                &fixture_event_wire(),
                &fixture_event(),
                1,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::InvalidReference)
    );
}

#[tokio::test]
async fn unsupported_reference_axes_fail_closed_instead_of_broadening_the_selection() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };
    catalog
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();

    let mut event = fixture_event();
    event.evidence_refs[0].transcript_span = "silently-broadened".to_owned();
    let event_wire = event.encode_to_vec();
    assert_eq!(
        catalog
            .open_event_reference(
                &access_context(),
                &event_wire,
                &event,
                0,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::InvalidReference)
    );
}

#[tokio::test]
async fn a_caller_envelope_must_match_the_exact_admitted_wire() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };
    catalog
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();
    let mut forged = fixture_event();
    forged.evidence_refs[0].channel_or_topic = "/camera/rear/raw".to_owned();

    assert_eq!(
        catalog
            .open_event_reference(
                &access_context(),
                &fixture_event_wire(),
                &forged,
                0,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::InvalidReference)
    );
}

#[tokio::test]
async fn default_policy_denies_before_storage_io() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::new(source);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };

    assert_eq!(
        catalog
            .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
            .await,
        Err(EvidenceCatalogError::PolicyDenied)
    );
}

#[tokio::test]
async fn event_scope_mismatch_fails_before_a_catalog_read() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::with_policy(source, FixturePolicy);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };
    catalog
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();
    let wrong_scope =
        EvidenceAccessContext::new(TENANT_ID, OTHER_SITE_ID, ACTOR_ID, "maintenance").unwrap();

    assert_eq!(
        catalog
            .open_event_reference(
                &wrong_scope,
                &fixture_event_wire(),
                &fixture_event(),
                0,
                &ReadCapability::CatalogLocator,
            )
            .await,
        Err(EvidenceCatalogError::ScopeMismatch)
    );
}

#[tokio::test]
async fn a_new_facade_instance_reopens_a_catalog_from_its_store() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let store = InMemoryMcapCatalogStore::default();
    let source = LocalMcapSource::new("fixture-root", &fixture_root, fixture_limits()).unwrap();
    let mut first = EvidenceCatalog::with_policy_and_store(source, FixturePolicy, store.clone());
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        expected_content: Some(fixture_digest()),
        privacy: PrivacyClass::SensitivePersonal,
    };
    first
        .index_mcap(&access_context(), &request, &ReadCapability::CatalogLocator)
        .await
        .unwrap();
    drop(first);

    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut restarted = EvidenceCatalog::with_policy_and_store(source, FixturePolicy, store);
    let opened = restarted
        .open_event_reference(
            &access_context(),
            &fixture_event_wire(),
            &fixture_event(),
            0,
            &ReadCapability::CatalogLocator,
        )
        .await
        .unwrap();

    assert_eq!(opened.content(), fixture_digest());
    assert_eq!(opened.messages().len(), 2);
}

fn fixture_event() -> EventEnvelope {
    EventEnvelope {
        event_id: EVENT_ID.to_vec(),
        tenant_id: TENANT_ID.to_vec(),
        site_id: SITE_ID.to_vec(),
        source_actor_id: ACTOR_ID.to_vec(),
        evidence_refs: vec![EvidenceReference {
            evidence_id: EVIDENCE_ID.to_vec(),
            start_time: Some(timestamp(MATCH_TIME)),
            end_time: None,
            frame_start: None,
            frame_end: None,
            region_2d: None,
            region_3d: None,
            coordinate_frame: String::new(),
            channel_or_topic: "/camera/front/raw".to_owned(),
            transcript_span: String::new(),
            metadata: None,
        }],
        ..EventEnvelope::default()
    }
}

fn fixture_event_wire() -> Vec<u8> {
    fixture_event().encode_to_vec()
}

fn access_context() -> EvidenceAccessContext {
    EvidenceAccessContext::new(TENANT_ID, SITE_ID, ACTOR_ID, "maintenance").unwrap()
}

struct FixturePolicy;

impl EvidenceAccessPolicy for FixturePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        context.tenant_id() == &TENANT_ID
            && context.site_id() == &SITE_ID
            && context.actor_id() == &ACTOR_ID
            && context.purpose() == "maintenance"
            && evidence_id == EvidenceId::new(EVIDENCE_ID)
    }

    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && privacy == PrivacyClass::SensitivePersonal
    }

    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && match locator {
                StableLocator::Local(local) => local.root_id() == "fixture-root",
                StableLocator::S3Compatible(s3) => {
                    s3.endpoint_origin() == "https://objects.site.example"
                        && s3.bucket() == "robot-evidence"
                }
            }
    }
}

fn timestamp(value: u64) -> Timestamp {
    Timestamp {
        seconds: i64::try_from(value / 1_000_000_000).unwrap(),
        nanos: i32::try_from(value % 1_000_000_000).unwrap(),
    }
}

fn fixture_limits() -> engram_mcap_adapter::IndexLimits {
    engram_mcap_adapter::IndexLimits {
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

fn fixture_digest() -> ContentSha256 {
    ContentSha256::from_bytes([
        0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad,
        0x85, 0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e,
        0x91, 0x87,
    ])
}
