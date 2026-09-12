//! A fresh keyless configured public reader consumes the actual canonical HUMAN Claim.
use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use native_identity_startup::material;
use native_mapping::human_teaching_claims::{admit_assertion, create_place, teaching_fixture};
use std::collections::BTreeMap;
use std::future::IntoFuture;
use tower::ServiceExt;

#[allow(
    clippy::too_many_lines,
    reason = "Keep the actual Claim, fresh HTTP/CLI read, no-write inventory and current revocation journey ordered"
)]
#[tokio::test]
#[ignore = "actual native teaching/current read owners through disposable PostgreSQL"]
async fn inspector_native_teaching_reads_canonical_human_claim_with_current_access() {
    let all = teaching_fixture();
    let mut run = native_mapping::prepare_with(all.clone()).await;
    create_place(&all).await;
    let assertion = admit_assertion(&all, &run).await;
    let import = HomewalkImportReceipt::decode(
        native_mapping::reconcile(&mut run)
            .await
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let import = Uuid::from_slice(&import.import_id).unwrap();
    let subject = fixture::id(&all["source_actors"]["model"]);
    let grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(10),
        )
        .await
        .unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let reader = configured(&all, &run, subject, grant.secret()).await;
    let capability = "native-teaching-inspector-capability-0123456789";
    let http = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, Arc::new(reader)).unwrap(),
    );
    let query = || {
        Request::builder()
            .uri(format!(
                "/v1/homewalk/imports/{import}/human-teachings/{assertion}"
            ))
            .header(crate::inspector::MEMORY_CAPABILITY_HEADER, capability)
            .body(Body::empty())
            .unwrap()
    };
    let absent = canonical_and_import_rows(&admin).await;
    assert_eq!(
        http.clone().oneshot(query()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        absent,
        canonical_and_import_rows(&admin).await,
        "GET cannot create the missing Claim"
    );
    let claim = run
        .store
        .append_native_human_teaching_claim(
            run.grants[2].secret(),
            import,
            assertion,
            &fixture::profile(),
            &mut run.owner,
        )
        .await
        .unwrap();
    let before = canonical_and_import_rows(&admin).await;
    let response = http.clone().oneshot(query()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let teaching: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 65_536).await.unwrap()).unwrap();
    assert_eq!(
        teaching["contract_version"],
        "engram.native-human-teaching-read/draft-v1"
    );
    assert_eq!(
        teaching["claim_id"],
        Uuid::from_bytes(claim.claim().claim_id().into_bytes()).to_string()
    );
    assert_eq!(teaching["proposer_type"], "HUMAN");
    assert_eq!(teaching["claim_status"], "PROPOSED");
    assert_eq!(teaching["predicate"], "normal_location");
    assert_eq!(teaching["place_entity_id"], all["canonical_place_id"]);
    assert_eq!(teaching["source_event_id"], assertion.to_string());
    assert_eq!(teaching["initial_confidence"], 0.0);
    assert_eq!(
        teaching["initial_confidence_ieee754_hex"],
        "0000000000000000"
    );
    assert_eq!(teaching["independently_observed"], false);
    assert!(!teaching["source_evidence"].as_array().unwrap().is_empty());
    refuses_damaged_memory(
        &http,
        &query,
        Uuid::from_bytes(claim.claim().claim_id().into_bytes()),
    )
    .await;
    let source = run.directory.0.join("document-10.bin");
    let original = std::fs::read(&source).unwrap();
    std::fs::write(&source, b"corrupt exact evidence").unwrap();
    assert_eq!(
        http.clone().oneshot(query()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    std::fs::write(&source, &original).unwrap();
    let hidden = run.directory.0.join("temporarily-unavailable.mcap");
    std::fs::rename(&source, &hidden).unwrap();
    assert_eq!(
        http.clone().oneshot(query()).await.unwrap().status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    std::fs::rename(hidden, source).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(axum::serve(listener, http.clone()).into_future());
    let actual = cli(&base, import, assertion, capability).await;
    assert!(
        actual.status.success(),
        "fresh CLI failed: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    let mut from_cli: serde_json::Value = serde_json::from_slice(&actual.stdout).unwrap();
    // JSON integers and floats have distinct serde representations; compare the
    // numeric prior and exact binary64 field without treating 0 versus 0.0 as new memory.
    assert_eq!(
        from_cli["initial_confidence"].as_f64(),
        teaching["initial_confidence"].as_f64()
    );
    from_cli["initial_confidence"] =
        serde_json::json!(from_cli["initial_confidence"].as_f64().unwrap());
    assert_eq!(from_cli, teaching);
    assert_eq!(
        before,
        canonical_and_import_rows(&admin).await,
        "read must not write or repair canonical memory"
    );
    run.store.revoke(grant.grant_id()).await.unwrap();
    assert_eq!(
        http.clone().oneshot(query()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let denied = cli(&base, import, assertion, capability).await;
    assert!(!denied.status.success());
    assert!(
        denied.stdout.is_empty(),
        "denied fresh client must not retain an answer"
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&denied.stderr).unwrap(),
        serde_json::json!({"error":{"code":"READ_UNAVAILABLE"}})
    );
    server.abort();
    let fresh_grant = run
        .store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(10),
        )
        .await
        .unwrap();
    let fresh = configured(&all, &run, subject, fresh_grant.secret()).await;
    let fresh = crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(capability, Arc::new(fresh)).unwrap(),
    );
    assert_eq!(
        fresh.clone().oneshot(query()).await.unwrap().status(),
        StatusCode::OK
    );
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let withdrawn = canonical_and_import_rows(&admin).await;
    assert_eq!(
        fresh.oneshot(query()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(withdrawn, canonical_and_import_rows(&admin).await);
}

async fn refuses_damaged_memory(
    http: &axum::Router,
    query: &impl Fn() -> Request<Body>,
    claim: Uuid,
) {
    // Only the disposable test administrator can simulate damaged append-only
    // storage. Public GET must refuse each state without repairing any row.
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let original = canonical_and_import_rows(&admin).await;
    for (table, column, backup) in [
        ("claims", "claim_id", "teaching_claim_baseline"),
        ("claim_edges", "from_claim_id", "teaching_edge_baseline"),
    ] {
        assert_eq!(
            admin
                .execute(
                    &format!("CREATE TEMP TABLE {backup} AS SELECT * FROM engram.{table} WHERE {column}=$1"),
                    &[&claim],
                )
                .await
                .unwrap(),
            1
        );
    }
    for (table, damage, restore) in [
        (
            "claims",
            "UPDATE engram.claims SET initial_confidence=0.75 WHERE claim_id=$1",
            "UPDATE engram.claims c SET initial_confidence=b.initial_confidence FROM teaching_claim_baseline b WHERE c.claim_id=b.claim_id",
        ),
        (
            "claim_edges",
            "UPDATE engram.claim_edges SET edge_kind='SUPPORTS' WHERE from_claim_id=$1",
            "UPDATE engram.claim_edges c SET edge_kind=b.edge_kind FROM teaching_edge_baseline b WHERE c.edge_id=b.edge_id",
        ),
        (
            "claim_edges",
            "DELETE FROM engram.claim_edges WHERE from_claim_id=$1",
            "INSERT INTO engram.claim_edges SELECT * FROM teaching_edge_baseline",
        ),
    ] {
        let tx = admin.transaction().await.unwrap();
        tx.batch_execute(&format!("ALTER TABLE engram.{table} DISABLE TRIGGER USER"))
            .await
            .unwrap();
        assert_eq!(tx.execute(damage, &[&claim]).await.unwrap(), 1);
        tx.batch_execute(&format!("ALTER TABLE engram.{table} ENABLE TRIGGER USER"))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let damaged = canonical_and_import_rows(&admin).await;
        assert_ne!(original, damaged);
        let response = http.clone().oneshot(query()).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{damage}");
        assert_eq!(response.headers()["cache-control"], "no-store");
        let body: serde_json::Value =
            serde_json::from_slice(&to_bytes(response.into_body(), 4096).await.unwrap()).unwrap();
        assert_eq!(
            body,
            serde_json::json!({"error": {
                "code": "ENGRAM_MEMORY_ACCESS_DENIED",
                "message": "memory Inspector access was denied",
                "retryable": false,
                "trace_id": null,
                "related_object_ids": [],
                "reason_code": null,
                "suggested_recovery": "Present the configured local memory capability."
            }})
        );
        assert_eq!(damaged, canonical_and_import_rows(&admin).await);
        let tx = admin.transaction().await.unwrap();
        tx.batch_execute(&format!("ALTER TABLE engram.{table} DISABLE TRIGGER USER"))
            .await
            .unwrap();
        assert_eq!(tx.execute(restore, &[]).await.unwrap(), 1);
        tx.batch_execute(&format!("ALTER TABLE engram.{table} ENABLE TRIGGER USER"))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(original, canonical_and_import_rows(&admin).await);
        assert_eq!(http.clone().oneshot(query()).await.unwrap().status(), StatusCode::OK);
    }
}

async fn cli(base: &str, import: Uuid, assertion: Uuid, capability: &str) -> std::process::Output {
    use tokio::io::AsyncWriteExt;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut process = tokio::process::Command::new(root.join("scripts/mise.sh"))
        .current_dir(&root)
        .args([
            "exec",
            "--",
            "node",
            "sdk/typescript/native-source/cli.mjs",
            "teaching",
            "--api",
            base,
            "--import",
            &import.to_string(),
            "--assertion",
            &assertion.to_string(),
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    input.write_all(capability.as_bytes()).await.unwrap();
    input.shutdown().await.unwrap();
    drop(input);
    tokio::time::timeout(Duration::from_secs(40), process.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

async fn configured(
    all: &serde_json::Value,
    run: &native_mapping::Run,
    subject: Uuid,
    secret: &CapabilitySecret,
) -> PostgresInspectorData {
    let context = fixture::context(all);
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
    let receiving = material::receiving(root, all, &run.document_manifest, &receiver);
    let descriptor = native_identity_startup::read_descriptor(all, root, &run.request);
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
            receiving,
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
    let database = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    values.insert("ENGRAM_DATABASE_URL".into(), database.clone());
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT".into(),
        subject.to_string(),
    );
    values.insert(
        "ENGRAM_INSPECTOR_NATIVE_READ_SECRET".into(),
        secret.expose_header(),
    );
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &database,
        context.tenant_id(),
        context.site_id(),
        context.operator_actor_id(),
        context.purpose(),
    ));
    crate::native_identity_startup::load_from(ownership, |key| values.get(key).cloned())
        .await
        .unwrap()
        .unwrap()
}
