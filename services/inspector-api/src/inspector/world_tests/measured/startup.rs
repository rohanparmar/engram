//! Production loader over the exact already-admitted measured fixture.
use super::*;
use engram_core::proto::{HomewalkArtifactKind, HomewalkHashProfile};
use serde_json::{json, Value};
use std::path::Path;
#[allow(
    dead_code,
    reason = "reuse canonical startup fixture material without copying unused helpers"
)]
#[path = "../../../../../hub/tests/homewalk/native_startup_material.rs"]
mod material;

#[allow(
    clippy::too_many_arguments,
    reason = "exact existing fixture inputs, no alternate production configuration"
)]
pub(in super::super) async fn load(
    all: &serde_json::Value,
    root: &std::path::Path,
    document_manifest: &[u8],
    request: &HomewalkVerifiedImportRequest,
    admin: &tokio_postgres::Client,
    subject: Uuid,
    secret: &CapabilitySecret,
    actor: Uuid,
    database: &str,
) -> PostgresInspectorData {
    let context = fixture::context(all);
    let ownership = Arc::new(OwnershipStore::test_candidate(
        database,
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    ));
    let receiver = material::receiver_only_login(admin).await;
    let policy: Vec<u8> = admin
        .query_one(
            "SELECT exact_policy FROM engram.site_event_local_policy",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let descriptor =
        super::super::super::native_identity_startup::read_descriptor(all, root, request);
    let mut values = BTreeMap::new();
    for (prefix, name, bytes) in [
        (
            "ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE",
            "source.json",
            all["source_profile_utf8"]
                .as_str()
                .unwrap()
                .as_bytes()
                .to_vec(),
        ),
        ("ENGRAM_HUB_LOCAL_SOURCE_POLICY", "policy.json", policy),
        (
            "ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING",
            "receiving.json",
            material::receiving(root, all, document_manifest, &receiver),
        ),
        (
            "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE",
            "identity-reader.json",
            serde_json::to_vec(&descriptor).unwrap(),
        ),
    ] {
        let pin = material::pin(root, name, &bytes);
        values.insert(
            format!("{prefix}_FILE"),
            pin["path"].as_str().unwrap().to_owned(),
        );
        values.insert(
            format!("{prefix}_SHA256"),
            pin["sha256"].as_str().unwrap().to_owned(),
        );
    }
    let refs = references();
    let measurement = measurement_reader(
        root,
        all,
        &[actor],
        [(&refs[0], CLOCK), (&refs[1], FRAME), (&refs[2], QUALITY)],
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_FILE".into(),
        measurement["path"].as_str().unwrap().to_owned(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256".into(),
        measurement["sha256"].as_str().unwrap().to_owned(),
    );
    values.insert("ENGRAM_DATABASE_URL".into(), database.to_owned());
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT".into(),
        subject.to_string(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SECRET".into(),
        secret.expose_header(),
    );
    admin
        .batch_execute("REVOKE INSERT ON engram.event_mcap_evidence_references FROM engram_app")
        .await
        .unwrap();
    let before = canonical_and_import_rows(admin).await;
    let loaded = crate::native_identity_startup::load_from(ownership.clone(), |key| {
        values.get(key).cloned()
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(canonical_and_import_rows(admin).await, before);
    let mut changed = values.clone();
    changed.insert(
        "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256".into(),
        "0".repeat(64),
    );
    assert!(
        crate::native_identity_startup::load_from(ownership, |key| changed.get(key).cloned())
            .await
            .is_err()
    );
    assert_eq!(canonical_and_import_rows(admin).await, before);
    loaded
}

fn measurement_reader(
    root: &Path,
    all: &Value,
    actors: &[Uuid],
    artifacts: [(&HomewalkArtifactReference, &[u8]); 3],
) -> Value {
    let installation: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    let mut descriptor = json!({
        "contract_version": "engram.local-native-measurement-reader/v1",
        "source_profile_sha256": installation["source_profile_sha256"],
        "service_actor_ids": actors.iter().map(Uuid::to_string).collect::<Vec<_>>(),
    });
    for (name, (reference, bytes)) in ["clock", "frame", "quality"].into_iter().zip(artifacts) {
        let mut artifact = material::pin(root, &format!("measurement-{name}.json"), bytes);
        let version = reference.artifact.as_ref().unwrap();
        artifact["reference"] = json!({
            "kind": HomewalkArtifactKind::try_from(reference.kind).unwrap().as_str_name(),
            "hash_profile": HomewalkHashProfile::try_from(reference.hash_profile).unwrap().as_str_name(),
            "artifact": {"name": version.name, "version": version.version,
                "content_hash": version.content_hash.iter().map(|byte| format!("{byte:02x}")).collect::<String>()},
        });
        descriptor[name] = artifact;
    }
    material::pin(
        root,
        "measurement-reader.json",
        &serde_json::to_vec(&descriptor).unwrap(),
    )
}
