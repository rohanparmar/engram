//! Exact local Evidence projection into the pinned native Rerun adapter.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use engram_rerun_adapter::{
    ExactArtifactLimits, ExactArtifactSha256, ExactEvidenceArtifact, NativeRerunAdapter,
};

use crate::event_evidence::{EventEvidence, ExactMcapProjectionError, MAX_RERUN_PROJECTION_BYTES};
use crate::inspector::{RerunOpenError, RerunOpenFuture, RerunOpenRequest, RerunOpener};

static OPAQUE_ARTIFACT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RerunConfigurationError {
    InvalidExecutable,
    InvalidArtifactRoot,
}

/// Production composition for one exact authorized Event-to-Rerun action.
pub(crate) struct ExactEvidenceRerunOpener {
    adapter: Arc<NativeRerunAdapter>,
    artifact_parent: PathBuf,
    evidence: Arc<EventEvidence>,
}

impl ExactEvidenceRerunOpener {
    pub(crate) fn new(
        executable: impl AsRef<OsStr>,
        artifact_parent: impl Into<PathBuf>,
        evidence: Arc<EventEvidence>,
    ) -> Result<Self, RerunConfigurationError> {
        let artifact_parent = artifact_parent.into();
        validate_artifact_parent(&artifact_parent)?;
        let adapter = NativeRerunAdapter::new(executable)
            .map_err(|_| RerunConfigurationError::InvalidExecutable)?;
        Ok(Self {
            adapter: Arc::new(adapter),
            artifact_parent,
            evidence,
        })
    }
}

impl RerunOpener for ExactEvidenceRerunOpener {
    fn authorize_capability(&self, capability: &str) -> bool {
        self.evidence.authorize_capability(capability)
    }

    fn open(&self, request: RerunOpenRequest) -> RerunOpenFuture<'_> {
        let adapter = Arc::clone(&self.adapter);
        let artifact_parent = self.artifact_parent.clone();
        let evidence = Arc::clone(&self.evidence);
        Box::pin(async move {
            let reservation = adapter.reserve().map_err(|_| RerunOpenError::Unavailable)?;
            let (projection, reservation) = evidence
                .project_exact_mcap_guarded(
                    request.exact_event_wire.as_ref(),
                    request.reference_ordinal,
                    reservation,
                )
                .await
                .map_err(map_projection_error)?;
            let opaque_name = opaque_artifact_name(
                projection.byte_integrity_sha256.as_bytes(),
                request.reference_ordinal,
            );
            tokio::task::spawn_blocking(move || {
                let artifact = ExactEvidenceArtifact::create(
                    &artifact_parent,
                    opaque_name,
                    &projection.bytes,
                    ExactArtifactSha256::from_bytes(*projection.byte_integrity_sha256.as_bytes()),
                    ExactArtifactLimits {
                        max_bytes: MAX_RERUN_PROJECTION_BYTES,
                    },
                )
                .map_err(|_| RerunOpenError::Unavailable)?;
                adapter
                    .launch_reserved(artifact, reservation)
                    .map(|_| ())
                    .map_err(|_| RerunOpenError::Unavailable)
            })
            .await
            .map_err(|_| RerunOpenError::Unavailable)?
        })
    }
}

const fn map_projection_error(error: ExactMcapProjectionError) -> RerunOpenError {
    match error {
        ExactMcapProjectionError::Missing => RerunOpenError::Missing,
        ExactMcapProjectionError::Unavailable => RerunOpenError::Unavailable,
        ExactMcapProjectionError::InvalidStoredState => RerunOpenError::InvalidStoredState,
        ExactMcapProjectionError::ResourceLimit => RerunOpenError::ResourceLimit,
        ExactMcapProjectionError::ContentChanged => RerunOpenError::ContentChanged,
    }
}

fn opaque_artifact_name(projection_sha256: &[u8; 32], reference_ordinal: u8) -> String {
    let sequence = OPAQUE_ARTIFACT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let unix_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let mut hasher = blake3::Hasher::new_derive_key("engram.rerun.opaque-artifact-name.v1");
    hasher.update(projection_sha256);
    hasher.update(&[reference_ordinal]);
    hasher.update(&sequence.to_be_bytes());
    hasher.update(&unix_nanos.to_be_bytes());
    hasher.update(&std::process::id().to_be_bytes());
    let digest = hasher.finalize();
    let mut name = String::with_capacity(37);
    for byte in &digest.as_bytes()[..16] {
        use std::fmt::Write as _;
        write!(name, "{byte:02x}").expect("writing into a String cannot fail");
    }
    name.push_str(".mcap");
    name
}

#[cfg(unix)]
fn validate_artifact_parent(path: &Path) -> Result<(), RerunConfigurationError> {
    use std::os::unix::fs::MetadataExt;

    if !path.is_absolute() {
        return Err(RerunConfigurationError::InvalidArtifactRoot);
    }
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|_| RerunConfigurationError::InvalidArtifactRoot)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() || metadata.mode() & 0o7777 != 0o700
    {
        return Err(RerunConfigurationError::InvalidArtifactRoot);
    }
    Ok(())
}

#[cfg(not(unix))]
const fn validate_artifact_parent(_: &Path) -> Result<(), RerunConfigurationError> {
    Err(RerunConfigurationError::InvalidArtifactRoot)
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::thread;
    use std::time::{Duration, Instant};

    use ed25519_dalek::SigningKey;
    use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
    use engram_core::proto::{
        EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, PrivacyClass,
    };
    use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
    use engram_mcap_adapter::{index_bytes, AdapterByteSha256};
    use prost::Message as _;
    use prost_types::Timestamp;

    use super::*;

    const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/golden_event.pb"
    ));
    const EVIDENCE_CAPABILITY: &str = "local-inspector-evidence-capability-0123456789";
    const MATCH_TIME: u64 = 1_700_000_000_000_000_101;
    const SOURCE_SEQUENCE: u64 = 9_007_199_254_740_993;
    const MCAP_SHA256: [u8; 32] = [
        0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad,
        0x85, 0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e,
        0x91, 0x87,
    ];
    const TEST_SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ];

    struct TestRoot(PathBuf);

    impl TestRoot {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "engram-rerun-integration-{}-{}",
                std::process::id(),
                OPAQUE_ARTIFACT_SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).expect("create private integration root");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .expect("make integration root private");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn opaque_artifact_names_are_semantic_free_and_distinct() {
        let first = opaque_artifact_name(&[0x11; 32], 0);
        let second = opaque_artifact_name(&[0x11; 32], 0);
        for name in [&first, &second] {
            let stem = name.strip_suffix(".mcap").expect("MCAP suffix");
            assert_eq!(stem.len(), 32);
            assert!(stem
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
        }
        assert_ne!(first, second);
    }

    #[test]
    fn projection_failures_map_without_values() {
        assert_eq!(
            map_projection_error(ExactMcapProjectionError::Missing),
            RerunOpenError::Missing
        );
        assert_eq!(
            map_projection_error(ExactMcapProjectionError::Unavailable),
            RerunOpenError::Unavailable
        );
        assert_eq!(
            map_projection_error(ExactMcapProjectionError::InvalidStoredState),
            RerunOpenError::InvalidStoredState
        );
        assert_eq!(
            map_projection_error(ExactMcapProjectionError::ResourceLimit),
            RerunOpenError::ResourceLimit
        );
        assert_eq!(
            map_projection_error(ExactMcapProjectionError::ContentChanged),
            RerunOpenError::ContentChanged
        );
    }

    #[tokio::test]
    async fn production_opener_composes_signed_catalog_projection_and_owned_launch() {
        let root = TestRoot::new();
        let artifact_parent = root.path().join("artifacts");
        fs::create_dir(&artifact_parent).expect("create artifact parent");
        fs::set_permissions(&artifact_parent, fs::Permissions::from_mode(0o700))
            .expect("make artifact parent private");
        let manifest = write_manifest(root.path());
        let evidence_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../adapters/mcap/fixtures")
            .canonicalize()
            .expect("resolve committed fixture root");
        let evidence = EventEvidence::load(
            &manifest,
            &evidence_root,
            crate::prototype_evidence_limits(),
            EVIDENCE_CAPABILITY,
        )
        .await
        .expect("load exact local catalog");

        let (executable, calls, captured) = write_fake_rerun(root.path());

        let opener = ExactEvidenceRerunOpener::new(&executable, &artifact_parent, evidence)
            .expect("configure production opener");
        assert!(opener.authorize_capability(EVIDENCE_CAPABILITY));
        assert!(!opener.authorize_capability("wrong-inspector-evidence-capability-0123456789"));
        let wire = supported_event_wire();
        opener
            .open(RerunOpenRequest {
                exact_event_wire: Arc::from(wire),
                reference_ordinal: 0,
            })
            .await
            .expect("launch exact signed projection");

        wait_for(&captured);
        let captured_bytes = fs::read(&captured).expect("read captured exact projection");
        let source_bytes = fs::read(evidence_root.join("synthetic-two-channel.mcap"))
            .expect("read committed source fixture");
        let limits = crate::prototype_evidence_limits();
        let source = index_bytes(
            &source_bytes,
            Some(AdapterByteSha256::from_bytes(MCAP_SHA256)),
            &limits,
        )
        .expect("index source fixture");
        let projected =
            index_bytes(&captured_bytes, None, &limits).expect("index captured exact projection");
        assert_eq!(projected.messages.len(), 2);
        assert_eq!(
            projected
                .messages
                .iter()
                .map(|message| message.data_byte_sha256)
                .collect::<Vec<_>>(),
            [
                source.messages[0].data_byte_sha256,
                source.messages[2].data_byte_sha256
            ]
        );

        let argv = fs::read_to_string(&calls).expect("read sanitized launch argv");
        assert!(argv.starts_with("--bind\n127.0.0.1\n--port\nauto\n"));
        assert!(!argv.contains("synthetic-two-channel.mcap"));
        assert!(!argv.contains(EVIDENCE_CAPABILITY));
        let deadline = Instant::now() + Duration::from_secs(5);
        while fs::read_dir(&artifact_parent)
            .expect("read artifact parent")
            .next()
            .is_some()
        {
            assert!(
                Instant::now() < deadline,
                "owned launch directory was not reaped"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn wait_for(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !path.exists() {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for fake Rerun"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn write_manifest(root: &Path) -> PathBuf {
        let manifest = root.join("manifest.json");
        fs::write(
            &manifest,
            serde_json::to_vec(&serde_json::json!({
                "profile": "engram.local-evidence-catalog/v0",
                "root_id": "fixture-root",
                "tenant_id": "01989abc-0000-7000-8000-000000000002",
                "site_id": "01989abc-0000-7000-8000-000000000003",
                "actor_id": "01989abc-0000-7000-8000-000000000004",
                "purpose": "local-inspection",
                "entries": [{
                    "evidence_id": "01989abc-0000-7000-8000-000000000009",
                    "relative_path": "synthetic-two-channel.mcap",
                    "content_sha256": "24ca1e65a06164e3af1b49f86bf2ad851888915882a134b3fa3c140d397e9187",
                    "privacy_class": "SENSITIVE_PERSONAL"
                }]
            }))
            .expect("serialize manifest"),
        )
        .expect("write manifest");
        manifest
    }

    fn write_fake_rerun(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let calls = root.join("calls");
        let captured = root.join("captured.mcap");
        let executable = root.join("rerun");
        fs::write(
            &executable,
            format!(
                "#!/bin/sh\n\
                 if [ \"$1\" = \"--version\" ]; then printf '%s\\n' 'rerun-cli 0.36.0'; exit 0; fi\n\
                 if [ \"$1\" = \"analytics\" ]; then [ \"$2\" = \"disable\" ]; exit $?; fi\n\
                 printf '%s\\n' \"$@\" > '{}'\n\
                 /bin/cp \"$5\" '{}'\n",
                calls.display(),
                captured.display()
            ),
        )
        .expect("write fake Rerun");
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700))
            .expect("make fake Rerun executable");
        (executable, calls, captured)
    }

    fn supported_event_wire() -> Vec<u8> {
        let mut event = EventEnvelope::decode(GOLDEN_WIRE).expect("decode golden Event");
        event.source_sequence = Some(SOURCE_SEQUENCE);
        let payload = event.payload.as_mut().expect("golden payload");
        let mut object = EvidenceObject::decode(payload.value.as_slice()).expect("decode Evidence");
        object.kind = EvidenceKind::Mcap as i32;
        "application/mcap".clone_into(&mut object.mime_type);
        object.byte_size = 857;
        object.sha256 = MCAP_SHA256.to_vec();
        object.privacy_class = PrivacyClass::SensitivePersonal as i32;
        payload.value = object.encode_to_vec();
        event.evidence_refs = vec![EvidenceReference {
            evidence_id: event.evidence_refs[0].evidence_id.clone(),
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
        }];
        event.content_hash.clear();
        event.signature = None;
        let unsigned = decode_and_validate(
            &event.encode_to_vec(),
            &[evidence_object_schema_registration()],
        )
        .expect("admit unsigned fixture");
        let key = SigningKey::from_bytes(&TEST_SEED);
        let validity =
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).expect("valid signing interval");
        sign(&unsigned, &SigningKeyRecord::new(&key, validity))
            .expect("sign exact fixture")
            .wire()
            .to_vec()
    }

    fn timestamp(value: u64) -> Timestamp {
        Timestamp {
            seconds: i64::try_from(value / 1_000_000_000).expect("seconds fit i64"),
            nanos: i32::try_from(value % 1_000_000_000).expect("nanoseconds fit i32"),
        }
    }
}
