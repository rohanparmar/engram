//! Exact production startup loader and retained native identity, using real owners.
use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use std::collections::BTreeMap;
use tower::ServiceExt;

#[path = "../../../../hub/tests/homewalk/native_startup_material.rs"]
pub(super) mod material;

#[allow(
    clippy::too_many_lines,
    reason = "preserves one ordered startup, immutable inventory and capability revocation scenario"
)]
#[tokio::test]
#[ignore = "actual native startup/current read owners through disposable PostgreSQL"]
async fn inspector_native_identity_pinned_startup_consumes_current_owner() {
    let all = native_mapping::fixture_data();
    let mut run = native_mapping::prepare_with(all.clone()).await;
    let receipt = HomewalkImportReceipt::decode(
        native_mapping::reconcile(&mut run)
            .await
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let observed = Uuid::from_slice(&receipt.entity_mappings[0].observed_entity_id).unwrap();
    let context = fixture::context(&all);
    let subject = fixture::id(&all["source_actors"]["model"]);
    let grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let policy: Vec<u8> = admin
        .query_one(
            "SELECT exact_policy FROM engram.site_event_local_policy",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let receiver = material::receiver_only_login(&admin).await;
    let root = &run.directory.0;
    let receiving = material::receiving(root, &all, &run.document_manifest, &receiver);
    // The read-only installation must not construct an unused human-teaching store.
    let mut receiving: serde_json::Value = serde_json::from_slice(&receiving).unwrap();
    receiving["human_teaching_assertions"] = serde_json::json!(true);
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
            serde_json::to_vec(&receiving).unwrap(),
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
    let database = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    values.insert("ENGRAM_DATABASE_URL".into(), database.clone());
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT".into(),
        subject.to_string(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SECRET".into(),
        grant.secret().expose_header(),
    );
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &database,
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    ));
    let descriptor = read_descriptor(&all, &run.directory.0, &run.request);
    let descriptor_pin = material::pin(
        root,
        "identity-reader.json",
        &serde_json::to_vec(&descriptor).unwrap(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE".into(),
        descriptor_pin["path"].as_str().unwrap().to_owned(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256".into(),
        descriptor_pin["sha256"].as_str().unwrap().to_owned(),
    );
    // Existing writer setup is finished. Reads must not execute even a no-op binding INSERT.
    admin
        .batch_execute("REVOKE INSERT ON engram.event_mcap_evidence_references FROM engram_app")
        .await
        .unwrap();
    let app_config: tokio_postgres::Config = database.parse().unwrap();
    let can_insert: bool = admin
        .query_one(
            "SELECT has_table_privilege($1, 'engram.event_mcap_evidence_references', 'INSERT')",
            &[&app_config.get_user().unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        !can_insert,
        "the consumer login must really lack binding INSERT"
    );
    let before = canonical_and_import_rows(&admin).await;
    let loaded = crate::native_identity_startup::load_from(ownership.clone(), |key| {
        values.get(key).cloned()
    })
    .await
    .unwrap()
    .unwrap();
    assert_eq!(before, canonical_and_import_rows(&admin).await);
    let capability = "native-startup-inspector-capability-0123456789";
    let http = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, Arc::new(loaded)).unwrap(),
    );
    let query = || {
        Request::builder()
            .uri(format!("/v1/homewalk/imports/{import}/identity"))
            .header(crate::inspector::MEMORY_CAPABILITY_HEADER, capability)
            .body(Body::empty())
            .unwrap()
    };
    let response = http.clone().oneshot(query()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65_536).await.unwrap()).unwrap();
    assert_eq!(body["identity_checks"][0]["status"], "CURRENT");
    assert_eq!(
        body["identity_checks"][0]["resolved_entity_id"],
        observed.to_string()
    );
    assert_eq!(body["canonical_observations_available"], false);
    assert_eq!(before, canonical_and_import_rows(&admin).await);

    // Every negative changes only trusted startup configuration, not canonical records.
    for (name, value) in [
        (
            "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT",
            "01989abc-0000-7000-0000-000000000002".to_owned(),
        ),
        ("ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256", "0".repeat(64)),
        (
            "ENGRAM_DATABASE_URL",
            format!("{database}?application_name=other-installation"),
        ),
    ] {
        let mut changed = values.clone();
        changed.insert(name.to_owned(), value);
        let error = crate::native_identity_startup::load_from(ownership.clone(), |key| {
            changed.get(key).cloned()
        })
        .await
        .err()
        .unwrap();
        assert_eq!(
            error,
            "native identity read configuration is unavailable or invalid"
        );
    }
    let wrong_scope = Arc::new(OwnershipStore::test_candidate(
        &database,
        context.tenant_id(),
        context.site_id(),
        id(99),
        context.purpose(),
    ));
    assert!(
        crate::native_identity_startup::load_from(wrong_scope, |key| values.get(key).cloned())
            .await
            .is_err()
    );
    assert_eq!(before, canonical_and_import_rows(&admin).await);
    // Re-pinned catalog bytes cannot replace the digest of an already indexed object.
    let mut changed_catalog: serde_json::Value = serde_json::from_slice(
        &std::fs::read(descriptor["catalog_manifest"]["path"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    changed_catalog["entries"][0]["contentSha256"] = serde_json::json!("0".repeat(64));
    let mut changed_descriptor = descriptor.clone();
    changed_descriptor["catalog_manifest"] = material::pin(
        root,
        "changed-catalog.json",
        &serde_json::to_vec(&changed_catalog).unwrap(),
    );
    let pin = material::pin(
        root,
        "changed-reader.json",
        &serde_json::to_vec(&changed_descriptor).unwrap(),
    );
    let mut changed = values.clone();
    changed.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE".into(),
        pin["path"].as_str().unwrap().to_owned(),
    );
    changed.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256".into(),
        pin["sha256"].as_str().unwrap().to_owned(),
    );
    let changed_owner = crate::native_identity_startup::load_from(ownership.clone(), |key| {
        changed.get(key).cloned()
    })
    .await
    .unwrap()
    .unwrap();
    let changed_http = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, Arc::new(changed_owner)).unwrap(),
    );
    assert!(matches!(
        changed_http.oneshot(query()).await.unwrap().status(),
        StatusCode::FORBIDDEN | StatusCode::SERVICE_UNAVAILABLE
    ));
    assert_eq!(before, canonical_and_import_rows(&admin).await);

    // An extra declared object without bytes or an index is not indexed at startup.
    let mut incomplete_catalog: serde_json::Value = serde_json::from_slice(
        &std::fs::read(descriptor["catalog_manifest"]["path"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let mut missing = incomplete_catalog["entries"][0].clone();
    missing["evidenceId"] = serde_json::json!(id(0xffee).to_string());
    missing["relativePath"] = serde_json::json!("not-present.mcap");
    incomplete_catalog["entries"]
        .as_array_mut()
        .unwrap()
        .push(missing);
    changed_descriptor["catalog_manifest"] = material::pin(
        root,
        "incomplete-catalog.json",
        &serde_json::to_vec(&incomplete_catalog).unwrap(),
    );
    let pin = material::pin(
        root,
        "incomplete-reader.json",
        &serde_json::to_vec(&changed_descriptor).unwrap(),
    );
    changed.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE".into(),
        pin["path"].as_str().unwrap().to_owned(),
    );
    changed.insert(
        "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256".into(),
        pin["sha256"].as_str().unwrap().to_owned(),
    );
    assert!(
        crate::native_identity_startup::load_from(ownership.clone(), |key| changed
            .get(key)
            .cloned())
        .await
        .unwrap()
        .is_some()
    );
    assert_eq!(before, canonical_and_import_rows(&admin).await);
    run.store.revoke(grant.grant_id()).await.unwrap();
    let after_revoke = canonical_and_import_rows(&admin).await;
    let denied = http.oneshot(query()).await.unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert_eq!(after_revoke, canonical_and_import_rows(&admin).await);
}

pub(super) fn read_descriptor(
    all: &serde_json::Value,
    root: &std::path::Path,
    request: &engram_core::proto::HomewalkVerifiedImportRequest,
) -> serde_json::Value {
    use sha2::{Digest, Sha256};
    let source: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let installation: serde_json::Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    let registrar = serde_json::json!({
        "contract_version":"engram.local-model-registrar/v1", "admission_scope":"local-development-only",
        "tenant_id":source["tenant_id"], "site_id":source["site_id"],
        "registrar_actor_id":all["source_actors"]["bridge"], "registrar_actor_type":"SERVICE",
        "purpose":source["purpose"], "privacy_class":source["privacy_class"]
    });
    let entries = request.import_request.as_ref().unwrap().source_evidence.iter().enumerate()
        .map(|(index, evidence)| {
            let relative = format!("document-{}.bin", index + 10);
            serde_json::json!({"evidenceId":Uuid::from_slice(&evidence.event_id).unwrap().to_string(),
                "relativePath":relative, "contentSha256":format!("{:x}",Sha256::digest(std::fs::read(root.join(&relative)).unwrap())),
                "privacyClass":"SENSITIVE_PERSONAL"})
        }).collect::<Vec<_>>();
    let manifest = serde_json::json!({
        "profile":"engram.local-evidence-catalog/v0", "rootId":"native-import-fixture",
        "tenantId":source["tenant_id"], "siteId":source["site_id"],
        "principalId":source["operator_actor_id"], "purpose":source["purpose"], "entries":entries
    });
    serde_json::json!({
        "contract_version":"engram.local-native-identity-reader/v1",
        "source_profile_sha256":installation["source_profile_sha256"],
        "signer_actor_id":all["source_actors"]["bridge"],
        "valid_from_seconds":1_700_000_000,"valid_from_nanos":0,
        "valid_until_seconds":1_900_000_000,"valid_until_nanos":0,
        "model_registrar_profile":material::pin(root,"model-reader.json",&serde_json::to_vec(&registrar).unwrap()),
        "privacy_pairs":[{"native":"RESTRICTED","engram":"PRIVACY_CLASS_SENSITIVE_PERSONAL"}],
        "entity_privacy_scope":["native-fixture-private"],
        "merge_minimum_probability":1.0,"merge_probability_tolerance":0.0,
        "catalog_manifest":material::pin(root,"read-catalog.json",&serde_json::to_vec(&manifest).unwrap()),
        "evidence_root":root,
        "mcap_limits":{"max_file_bytes":65536,"max_record_bytes":65536,"max_chunks":16,
            "max_decoded_chunk_bytes":65536,"max_total_decoded_chunk_bytes":65536,
            "max_schema_records":16,"max_schema_bytes":65536,"max_channel_records":16,
            "max_message_records":256,"max_message_bytes":65536,"max_metadata_records":16,
            "max_metadata_bytes":65536,"max_string_bytes":4096,"max_attachment_records":16}
    })
}
