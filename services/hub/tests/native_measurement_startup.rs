//! Pinned local measurement configuration through the public startup interface.
use std::path::PathBuf;

use engram_hub::homewalk::admission::LocalHomewalkContext;
use engram_hub::homewalk::startup::LocalReceivingStartup;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const ACTOR: &str = "01989abc-0000-7000-8000-000000000053";
const CLOCK: &[u8] = br#"{"contract_version":"engram.homewalk-clock-limits/v1","name":"clock","version":"1","maximum_uncertainty_ns":0}"#;
const FRAME: &[u8] = br#"{"contract_version":"engram.homewalk-frame-limits/v1","name":"frame","version":"1","coordinate_frame":"map","maximum_age_ns":1,"up_axis":"Z"}"#;
const QUALITY: &[u8] = br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.0,"maximum_support_gap_m":0.0}"#;

struct Fixture {
    root: PathBuf,
    context: LocalHomewalkContext,
    descriptor: Value,
}

impl Fixture {
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("engram-measurement-startup-{}", Uuid::now_v7()));
        std::fs::create_dir(&root).unwrap();
        let all: Value = serde_json::from_slice(include_bytes!(
            "../../../specs/homewalk-demo/v1/fixtures/native-import.json"
        ))
        .unwrap();
        let context = LocalHomewalkContext::decode_profile(
            all["source_profile_utf8"].as_str().unwrap().as_bytes(),
        )
        .unwrap();
        let installation: Value =
            serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
        let mut descriptor = json!({
            "contract_version": "engram.local-native-measurement-reader/v1",
            "source_profile_sha256": installation["source_profile_sha256"],
            "service_actor_ids": [ACTOR],
        });
        for (name, kind, bytes) in [
            ("clock", "HOMEWALK_ARTIFACT_KIND_CLOCK_QUALIFICATION", CLOCK),
            ("frame", "HOMEWALK_ARTIFACT_KIND_FRAME_QUALIFICATION", FRAME),
            ("quality", "HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE", QUALITY),
        ] {
            let path = root.join(format!("{name}.json"));
            std::fs::write(&path, bytes).unwrap();
            let digest = format!("{:x}", Sha256::digest(bytes));
            descriptor[name] = json!({"path": path, "sha256": digest,
                "reference": {"kind": kind,
                    "hash_profile": "HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES",
                    "artifact": {"name": name, "version": "1", "content_hash": digest}}});
        }
        Self {
            root,
            context,
            descriptor,
        }
    }

    fn pin(&self, descriptor: &Value) -> (PathBuf, String) {
        let bytes = serde_json::to_vec(descriptor).unwrap();
        let path = self.root.join("reader.json");
        std::fs::write(&path, &bytes).unwrap();
        (path, format!("{:x}", Sha256::digest(&bytes)))
    }

    fn rewrite_artifact(&mut self, name: &str, bytes: &[u8]) {
        std::fs::write(self.descriptor[name]["path"].as_str().unwrap(), bytes).unwrap();
        let digest = format!("{:x}", Sha256::digest(bytes));
        self.descriptor[name]["sha256"] = json!(digest);
        self.descriptor[name]["reference"]["artifact"]["content_hash"] = json!(digest);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

#[tokio::test]
async fn native_measurement_startup_reopens_exact_retained_artifact_references() {
    let fixture = Fixture::new();
    let (path, digest) = fixture.pin(&fixture.descriptor);
    let profile = LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
        .await
        .unwrap();
    for (reference, (kind, name, bytes)) in profile.artifact_references().iter().zip([
        (11, "clock", CLOCK),
        (12, "frame", FRAME),
        (7, "quality", QUALITY),
    ]) {
        assert_eq!(reference.kind, kind);
        assert_eq!(reference.hash_profile, 1);
        let artifact = reference.artifact.as_ref().unwrap();
        assert_eq!(artifact.name, name);
        assert_eq!(artifact.version, "1");
        assert_eq!(artifact.content_hash, Sha256::digest(bytes).to_vec());
    }
}

#[tokio::test]
async fn native_measurement_startup_refuses_changed_scope_actors_and_reference_contracts() {
    let fixture = Fixture::new();
    for (pointer, value) in [
        ("/contract_version", json!("other/v1")),
        ("/source_profile_sha256", json!("00".repeat(32))),
        ("/service_actor_ids", json!([])),
        ("/service_actor_ids", json!([ACTOR, ACTOR])),
        ("/service_actor_ids", json!(vec![ACTOR; 257])),
        (
            "/service_actor_ids",
            json!(["01989ABC-0000-7000-8000-000000000053"]),
        ),
        (
            "/service_actor_ids",
            json!(["01989abc-0000-4000-8000-000000000053"]),
        ),
        (
            "/clock/reference/kind",
            json!("HOMEWALK_ARTIFACT_KIND_WORLD_PROFILE"),
        ),
        (
            "/frame/reference/hash_profile",
            json!("HOMEWALK_HASH_PROFILE_ENGRAM_SKILL_SOURCE_V0"),
        ),
        ("/quality/reference/artifact/name", json!("another-quality")),
        ("/quality/reference/artifact/version", json!("2")),
        (
            "/quality/reference/artifact/content_hash",
            json!("00".repeat(32)),
        ),
        ("/clock/sha256", json!("00".repeat(32))),
    ] {
        let mut changed = fixture.descriptor.clone();
        *changed.pointer_mut(pointer).unwrap() = value;
        let (path, digest) = fixture.pin(&changed);
        assert!(
            LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
                .await
                .is_err(),
            "accepted changed {pointer}"
        );
    }
    for pointer in [
        "",
        "/clock",
        "/clock/reference",
        "/clock/reference/artifact",
    ] {
        let mut changed = fixture.descriptor.clone();
        changed
            .pointer_mut(pointer)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), json!(true));
        let (path, digest) = fixture.pin(&changed);
        assert!(
            LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
                .await
                .is_err(),
            "accepted unknown field in {pointer}"
        );
    }
}

#[tokio::test]
async fn native_measurement_startup_preserves_artifact_decoder_and_exact_byte_bounds() {
    let mut fixture = Fixture::new();
    for bytes in [
        b"".to_vec(),
        br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":-0.1,"maximum_support_gap_m":0.0}"#.to_vec(),
        br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.0}"#.to_vec(),
        br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.0,"maximum_support_gap_m":0.0,"qualified":true}"#.to_vec(),
    ] {
        fixture.rewrite_artifact("quality", &bytes);
        let (path, digest) = fixture.pin(&fixture.descriptor);
        assert!(LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
            .await.is_err());
    }
    fixture.rewrite_artifact("quality", QUALITY);
    for (size, accepted) in [(16_384, true), (16_385, false)] {
        let mut bytes = CLOCK.to_vec();
        bytes.resize(size, b' ');
        fixture.rewrite_artifact("clock", &bytes);
        let (path, digest) = fixture.pin(&fixture.descriptor);
        assert_eq!(
            LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
                .await
                .is_ok(),
            accepted
        );
    }
    fixture.rewrite_artifact("clock", CLOCK);
    for (size, accepted) in [(65_536, true), (65_537, false)] {
        let mut bytes = serde_json::to_vec(&fixture.descriptor).unwrap();
        bytes.resize(size, b' ');
        let path = fixture.root.join("reader.json");
        std::fs::write(&path, &bytes).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        assert_eq!(
            LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
                .await
                .is_ok(),
            accepted
        );
    }
}

#[tokio::test]
async fn native_measurement_startup_refuses_changed_descriptor_and_artifact_bytes() {
    let fixture = Fixture::new();
    let (path, digest) = fixture.pin(&fixture.descriptor);
    std::fs::write(&path, b"{}").unwrap();
    assert!(
        LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
            .await
            .is_err()
    );
    let (path, digest) = fixture.pin(&fixture.descriptor);
    std::fs::write(fixture.descriptor["clock"]["path"].as_str().unwrap(), b"{}").unwrap();
    assert!(
        LocalReceivingStartup::read_measurement_profile(&path, &digest, &fixture.context)
            .await
            .is_err()
    );
}
