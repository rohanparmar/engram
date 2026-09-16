//! Configured public identity refusal and name ambiguity boundaries.
use super::*;

async fn admit(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageIdentity,
) -> String {
    admit_with_review(f, process, intent, &f.capabilities["review"]).await
}

async fn admit_with_review(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageIdentity,
    review: &str,
) -> String {
    let id = Uuid::now_v7();
    let wire = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["human"]),
        id.as_bytes(),
        image_identity_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    assert_eq!(
        post(
            process.address,
            "/v1/homewalk/human-image-identity-assertions",
            ADMISSION,
            review,
            wire,
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    format!(
        "/v2/homewalk/source-imports/{}/image-identities/{id}",
        Uuid::from_slice(&intent.source_import_id).unwrap()
    )
}

async fn consume(f: &PersonalFixture, process: &Process, path: &str) -> (StatusCode, Vec<u8>) {
    post(
        process.address,
        path,
        VERSION,
        &f.capabilities["import"],
        vec![],
        None,
    )
    .await
}

#[allow(
    clippy::too_many_lines,
    reason = "one ordered expiry probe must observe valid authority at append and complete atomic rollback"
)]
async fn expire_after_append(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageIdentity,
    review: bool,
) {
    use std::time::Duration;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let capability_file = f.directory.0.join(format!("{}.private", Uuid::now_v7()));
    let (actor, role, kind) = if review {
        ("human", "HUMAN", "REVIEW")
    } else {
        ("bridge", "BRIDGE", "IMPORT")
    };
    let grant = super::super::invoke(
        &f.directory.0,
        "issue-capability",
        &json!({"contract_version":"engram.local-homewalk-capability-issue/v1",
            "source_configuration":f.source_configuration,"actor_id":f.all["source_actors"][actor],
            "source_role":role,"capability_kind":kind,"ttl_ms":15000,
            "capability_file":capability_file}),
    )
    .await;
    assert_eq!(grant["status"], "CAPABILITY_ISSUED");
    let secret = std::fs::read_to_string(capability_file).unwrap();
    let path = admit_with_review(
        f,
        process,
        intent,
        if review {
            &secret
        } else {
            &f.capabilities["review"]
        },
    )
    .await;
    let before = client::inventory(&admin).await;
    let expires = chrono::DateTime::parse_from_rfc3339(grant["expires_at"].as_str().unwrap())
        .unwrap()
        .with_timezone(&chrono::Utc);
    // Only this disposable database is instrumented. The trigger delays the final
    // append until the real operator-issued grant expires, within production limits.
    admin
        .batch_execute(&format!(
            "CREATE FUNCTION engram.identity_test_expiry() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN PERFORM pg_sleep(GREATEST(0.0, EXTRACT(EPOCH FROM
            (TIMESTAMP WITH TIME ZONE '{}' - clock_timestamp()))) + 0.05); RETURN NEW; END $$;
        CREATE TRIGGER identity_test_expiry AFTER INSERT ON engram.homewalk_image_identities
        FOR EACH ROW EXECUTE FUNCTION engram.identity_test_expiry();",
            expires.to_rfc3339()
        ))
        .await
        .unwrap();
    let secret = if review {
        f.capabilities["import"].clone()
    } else {
        secret
    };
    let address = process.address;
    let request_path = path.clone();
    let request =
        tokio::spawn(
            async move { post(address, &request_path, VERSION, &secret, vec![], None).await },
        );
    let reader = tokio::time::timeout(Duration::from_secs(14), async {
        loop {
            let rows = admin.query(
                "SELECT pid FROM pg_stat_activity WHERE datname=current_database()
                 AND wait_event='PgSleep' AND query LIKE '%INSERT INTO engram.homewalk_image_identities%'",
                &[],
            ).await.unwrap();
            if let Some(row) = rows.first() { assert_eq!(rows.len(), 1); break row.get::<_, i32>(0); }
            assert!(!request.is_finished(), "request must reach the instrumented append");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.expect("observe final append while its grant is still valid");
    assert!(!request.is_finished());
    assert!(
        admin
            .query_one("SELECT clock_timestamp()<$1", &[&expires])
            .await
            .unwrap()
            .get::<_, bool>(0),
        "grant must be valid when the request reaches its final append"
    );
    let refused = tokio::time::timeout(Duration::from_secs(10), request)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(refused.0, StatusCode::FORBIDDEN);
    admin
        .batch_execute(
            "DROP TRIGGER identity_test_expiry ON engram.homewalk_image_identities;
        DROP FUNCTION engram.identity_test_expiry();",
        )
        .await
        .unwrap();
    assert_eq!(read(f, process, &path).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        client::inventory(&admin).await,
        before,
        "no identity effects after grant expiry"
    );
    println!(
        "image_identity_expiry_after_append={}",
        json!({"consumer_pid":reader,
        "review_grant":review,"consumer_status":403,"grant_expires_at":expires.to_rfc3339()})
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals, current HUMAN identity permissions and configured public refusals"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered public identity decisions, exact retries and authorization refusals share one owned fixture"
)]
async fn personal_image_identity_refuses_substitutions_and_revoked_review_without_effects() {
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let f = PersonalFixture::with_permissions(FixtureProfile::Bounded22ba9d8, false, true).await;
    let mut process = Process::start(f.files.command());
    let command = f.admit(&cli, &process).await;
    f.files.assert_redacted(&process.stop());
    let mut process = f.start();
    let imported = post(
        process.address,
        "/v2/homewalk/source-imports",
        IMPORT,
        &f.capabilities["import"],
        command.encode_to_vec(),
        Some("identity-refusals"),
    )
    .await;
    assert_eq!(imported.0, StatusCode::OK);
    let receipt = HomewalkSourceImportReceipt::decode(imported.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, 3);
    let teaching = f.teaching(&command, &receipt);
    let original = HomewalkHumanImageIdentity {
        contract_version: VERSION.into(),
        scope: teaching.scope,
        source_import_id: receipt.import_id.clone(),
        source_import_request_sha256: receipt.request_sha256,
        image: teaching.image,
        entity_type: 3,
        identity: teaching.object,
    };
    let path = admit(&f, &process, &original).await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before = client::inventory(&admin).await;
    assert_eq!(read(&f, &process, &path).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        post(
            process.address,
            &path,
            VERSION,
            &f.capabilities["capture"],
            vec![],
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client::inventory(&admin).await,
        before,
        "denied reads/writers never repair canonical effects"
    );
    let first = consume(&f, &process, &path).await;
    assert_eq!(first.0, StatusCode::OK);
    let first: Value = serde_json::from_slice(&first.1).unwrap();
    // Identical labels in distinct explicit HUMAN decisions never merge entities.
    let second_path = admit(&f, &process, &original).await;
    let second = consume(&f, &process, &second_path).await;
    assert_eq!(second.0, StatusCode::OK);
    let second: Value = serde_json::from_slice(&second.1).unwrap();
    assert_ne!(
        first["effects"]["entity_id"],
        second["effects"]["entity_id"]
    );
    let first_id = Uuid::parse_str(first["effects"]["entity_id"].as_str().unwrap()).unwrap();
    let mut selected = original.clone();
    selected.identity.as_mut().unwrap().decision = Some(Decision::SelectExistingEntityId(
        first_id.as_bytes().to_vec(),
    ));
    let selected_path = admit(&f, &process, &selected).await;
    let reused = consume(&f, &process, &selected_path).await;
    assert_eq!(reused.0, StatusCode::OK);
    let reused: Value = serde_json::from_slice(&reused.1).unwrap();
    assert_eq!(
        reused["effects"]["entity_id"],
        first["effects"]["entity_id"]
    );
    assert!(reused["effects"]["alias_id"].is_null());
    for mutation in 0..3 {
        let mut wrong = selected.clone();
        match mutation {
            0 => wrong.entity_type = 4,
            1 => wrong.source_import_request_sha256[0] ^= 1,
            _ => wrong.image.as_mut().unwrap().message_wire_sha256[0] ^= 1,
        }
        let wrong_path = admit(&f, &process, &wrong).await;
        let before = client::inventory(&admin).await;
        assert_eq!(
            consume(&f, &process, &wrong_path).await.0,
            StatusCode::FORBIDDEN,
            "substitution {mutation}"
        );
        assert_eq!(
            read(&f, &process, &wrong_path).await.0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client::inventory(&admin).await,
            before,
            "substitution {mutation} must roll back all effects"
        );
    }
    for review in [false, true] {
        expire_after_append(&f, &process, &original, review).await;
    }
    let pending = admit(&f, &process, &original).await;
    f.revoke("review").await;
    let before = client::inventory(&admin).await;
    for attempted in [&pending, &path] {
        assert_eq!(
            consume(&f, &process, attempted).await.0,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(client::inventory(&admin).await, before);
    // An expired/revoked write grant does not erase historical identity. A fresh
    // independent MEMORY_READ still checks current source policy and evidence.
    assert_eq!(read(&f, &process, &path).await.0, StatusCode::OK);
    let original_path = f
        .directory
        .0
        .join(format!("document-{}.bin", f.assertion.documents.len()));
    let retained = std::fs::read(&original_path).unwrap();
    std::fs::write(&original_path, b"corrupt owned test evidence").unwrap();
    assert_eq!(read(&f, &process, &path).await.0, StatusCode::FORBIDDEN);
    std::fs::remove_file(&original_path).unwrap();
    // The native document owner distinguishes unavailable storage from changed bytes.
    assert_eq!(
        read(&f, &process, &path).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    std::fs::write(original_path, retained).unwrap();
    assert_eq!(
        client::inventory(&admin).await,
        before,
        "reads may not repair unavailable evidence"
    );
    f.files.assert_redacted(&process.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded originals and exact closed receiving/v10 startup"]
async fn personal_image_identity_is_explicit_and_legacy_receivers_stay_closed() {
    let mut f =
        PersonalFixture::with_permissions(FixtureProfile::Bounded22ba9d8, false, true).await;
    let original = f.files.receiving();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before = client::inventory(&admin).await;
    for mutation in 0..4 {
        let mut changed = original.clone();
        match mutation {
            0 => {
                changed
                    .as_object_mut()
                    .unwrap()
                    .remove("image_identity_contract");
            }
            1 => {
                changed["image_identity_contract"] =
                    "engram.homewalk-human-image-teaching/v1".into();
            }
            2 => changed["contract_version"] = "engram.local-homewalk-receiving/v9".into(),
            _ => changed["image_history_contract"] = "unsupported".into(),
        }
        f.files.set_receiving(&changed);
        f.files.assert_rejected(f.files.command());
        assert_eq!(client::inventory(&admin).await, before);
    }
    let mut old = original.clone();
    old["contract_version"] = "engram.local-homewalk-receiving/v9".into();
    old.as_object_mut()
        .unwrap()
        .remove("image_identity_contract");
    f.files.set_receiving(&old);
    let mut process = Process::start(f.files.command());
    for path in [
        "/v1/homewalk/human-image-identity-assertions".to_owned(),
        format!(
            "/v2/homewalk/source-imports/{}/image-identities/{}",
            Uuid::now_v7(),
            Uuid::now_v7()
        ),
    ] {
        // The legacy router has no new handler, regardless of a wider installed source policy.
        let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
        let response = client
            .request(
                Request::post(format!("http://{}{path}", process.address))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(client::inventory(&admin).await, before);
    f.files.assert_redacted(&process.stop());
}
