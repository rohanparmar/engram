//! Original personal input and immutable HUMAN correction through configured HTTP.
use super::*;
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use engram_core::homewalk_image_correction::{image_correction_schema_registrations, VERSION};
use engram_core::proto::{
    homewalk_image_entity_intent::Decision, scalar_value::Value as Scalar, CorrectionAssertion,
    HomewalkHumanImageCorrection, HomewalkHumanImageTeaching, ScalarValue,
};
use hyper_util::{client::legacy::Client, rt::TokioExecutor};

const ADMISSION: &str = "engram.homewalk-human-image-correction-admission/v1";
const HISTORY: &str = "engram.homewalk-image-teaching-history/v1";

#[path = "correction/authorization.rs"]
mod authorization;

#[path = "correction/compatibility.rs"]
mod compatibility;

#[path = "correction/refusals.rs"]
mod refusals;

#[path = "correction/lost_response.rs"]
mod lost_response;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Journey {
    Cold,
    DatabaseRestart,
    Authorization,
    FrozenReadFirst,
    FrozenCorrectionFirst,
}

pub(super) async fn teach(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageTeaching,
) -> (Uuid, Value) {
    let id = Uuid::now_v7();
    let wire = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["human"]),
        id.as_bytes(),
        image_teaching_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    assert_eq!(
        post(
            process.address,
            "/v1/homewalk/human-image-teaching-assertions",
            "engram.homewalk-human-image-teaching-admission/v1",
            &f.capabilities["review"],
            wire,
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    let path = format!(
        "/v2/homewalk/source-imports/{}/image-teachings/{id}",
        Uuid::from_slice(&intent.source_import_id).unwrap()
    );
    let result = post(
        process.address,
        &path,
        TEACHING,
        &f.capabilities["import"],
        vec![],
        None,
    )
    .await;
    assert_eq!(result.0, StatusCode::OK);
    (id, serde_json::from_slice(&result.1).unwrap())
}

async fn query(
    f: &PersonalFixture,
    process: &Process,
    object: &str,
    history: bool,
) -> (StatusCode, Vec<u8>) {
    query_at(process.address, &f.capabilities["memory"], object, history).await
}

async fn query_at(
    address: std::net::SocketAddr,
    secret: &str,
    object: &str,
    history: bool,
) -> (StatusCode, Vec<u8>) {
    query_selector(address, secret, &format!("object_id={object}"), history).await
}

async fn query_selector(
    address: std::net::SocketAddr,
    secret: &str,
    selector: &str,
    history: bool,
) -> (StatusCode, Vec<u8>) {
    let (path, contract) = if history {
        ("/v1/homewalk/image-teaching-history", HISTORY)
    } else {
        ("/v2/homewalk/image-teachings", TEACHING)
    };
    let request = Request::get(format!("http://{address}{path}?{selector}"))
        .header("x-engram-memory-capability", secret)
        .header("x-engram-homewalk-contract", contract)
        .body(Body::empty())
        .unwrap();
    let response = Client::builder(TokioExecutor::new())
        .build_http::<Body>()
        .request(request)
        .await
        .unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let status = response.status();
    let body = to_bytes(Body::new(response.into_body()), 1_048_576)
        .await
        .unwrap();
    (status, body.to_vec())
}

async fn signed_correction(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageCorrection,
) -> String {
    signed_correction_with_review(f, process, intent, &f.capabilities["review"]).await
}

async fn signed_correction_with_review(
    f: &PersonalFixture,
    process: &Process,
    intent: &HomewalkHumanImageCorrection,
    review: &str,
) -> String {
    let id = Uuid::now_v7();
    let wire = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["human"]),
        id.as_bytes(),
        image_correction_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    assert_eq!(
        post(
            process.address,
            "/v1/homewalk/human-image-correction-assertions",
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
        "/v1/homewalk/source-imports/{}/image-teachings/{}/corrections/{id}",
        Uuid::from_slice(&intent.source_import_id).unwrap(),
        Uuid::from_slice(&intent.image_assertion_event_id).unwrap()
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "original personal producer material, explicit new HUMAN policy permission, configured correction/history and cold Hub"]
async fn personal_image_correction_preserves_original_history_after_cold_restart() {
    exercise(Journey::Cold).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated owned PostgreSQL restart, original personal input and installed history CLI"]
async fn personal_image_correction_survives_database_process_restart() {
    exercise(Journey::DatabaseRestart).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "independent IMPORT/REVIEW revocation, expiry during an observed lock, and post-append rollback"]
async fn personal_image_correction_rechecks_controller_and_rolls_back_failed_append() {
    exercise(Journey::Authorization).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned previous receiver and controlled read-before-correction lock schedule"]
async fn personal_image_correction_waits_for_frozen_reader_before_commit() {
    exercise(Journey::FrozenReadFirst).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned previous receiver and controlled correction-before-read lock schedule"]
async fn personal_image_correction_fences_frozen_reader_after_commit() {
    exercise(Journey::FrozenCorrectionFirst).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered original upgrade, immutable correction/retry, cold public reads and independent revocations share one owned fixture"
)]
async fn exercise(journey: Journey) {
    exercise_profile(journey, FixtureProfile::Original3def75f).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered original import, immutable correction/retry, cold reads and independent revocations share one owned fixture"
)]
pub(super) async fn exercise_profile(journey: Journey, fixture_profile: FixtureProfile) {
    let consumer_control = std::env::var_os("ENGRAM_MEMORY_CONSUMER_CONTROL");
    assert!(consumer_control.is_none() || journey == Journey::Cold);
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let mut f = PersonalFixture::with_profile(fixture_profile, true).await;
    let mut bootstrap = Process::start(f.files.command());
    let command = f.admit(&cli, &bootstrap).await;
    f.files.assert_redacted(&bootstrap.stop());
    let mut process = f.start();
    let imported = post(
        process.address,
        "/v2/homewalk/source-imports",
        IMPORT,
        &f.capabilities["import"],
        command.encode_to_vec(),
        Some("correction-original-source"),
    )
    .await;
    assert_eq!(imported.0, StatusCode::OK);
    let receipt = HomewalkSourceImportReceipt::decode(imported.1.as_slice()).unwrap();
    let mut original = f.teaching(&command, &receipt);
    std::fs::write(&cli.scope, original.scope.as_ref().unwrap().encode_to_vec()).unwrap();
    original.initial_confidence = Some(0.75);
    let (assertion, first) = teach(&f, &process, &original).await;
    let object = first["effects"]["object_entity_id"].as_str().unwrap();
    let original_claim = first["effects"]["claim_id"].as_str().unwrap();
    let mut other = original.clone();
    for (endpoint, name) in [
        (&mut other.object, "blue field notebook"),
        (&mut other.place, "office shelf"),
    ] {
        let Decision::CreateDistinct(named) = endpoint.as_mut().unwrap().decision.as_mut().unwrap()
        else {
            panic!("distinct fixture intent")
        };
        named.name = name.into();
    }
    let (_, second) = teach(&f, &process, &other).await;
    let replacement = second["effects"]["place_entity_id"].as_str().unwrap();
    assert_ne!(
        first["effects"]["object_entity_id"],
        second["effects"]["object_entity_id"]
    );
    assert_eq!(query(&f, &process, object, false).await.0, StatusCode::OK);
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let retained = admin
        .query(
            "SELECT claim_id,append_request_sha256 FROM engram.claims ORDER BY claim_id",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|r| (r.get::<_, Uuid>(0), r.get::<_, Vec<u8>>(1)))
        .collect::<Vec<_>>();
    let mut frozen = matches!(
        journey,
        Journey::FrozenReadFirst | Journey::FrozenCorrectionFirst
    )
    .then(|| compatibility::start_frozen(&f));
    if let Some(reader) = &frozen {
        assert_eq!(query(&f, reader, object, false).await.0, StatusCode::OK);
    }
    // Upgrade receiving configuration only; retain existing profile, policy,
    // source import, canonical identities, capabilities and original index.
    f.files.assert_redacted(&process.stop());
    let mut config = f.files.receiving();
    config["contract_version"] = match fixture_profile {
        FixtureProfile::Original3def75f => "engram.local-homewalk-receiving/v7",
        FixtureProfile::B830c82 => "engram.local-homewalk-receiving/v8",
        FixtureProfile::Bounded22ba9d8 => "engram.local-homewalk-receiving/v9",
    }
    .into();
    config["image_history_contract"] = HISTORY.into();
    f.files.set_receiving(&config);
    let mut process = f.start();
    let intent = HomewalkHumanImageCorrection {
        contract_version: VERSION.into(),
        scope: original.scope.clone(),
        source_import_id: original.source_import_id.clone(),
        source_import_request_sha256: original.source_import_request_sha256.clone(),
        image_assertion_event_id: assertion.as_bytes().to_vec(),
        target_claim_id: Uuid::parse_str(original_claim).unwrap().as_bytes().to_vec(),
        correction: Some(CorrectionAssertion {
            subject_entity_id: Uuid::parse_str(object).unwrap().as_bytes().to_vec(),
            predicate: "normal_location".into(),
            corrected_value: Some(ScalarValue {
                value: Some(Scalar::EntityId(
                    Uuid::parse_str(replacement).unwrap().as_bytes().to_vec(),
                )),
            }),
        }),
        world_valid_time: original.world_valid_time,
        initial_confidence: Some(0.0),
        reason: "I chose the wrong usual storage place; use the office shelf.".into(),
    };
    refusals::changed_intents(&f, &process, &intent, &first, &second).await;
    let correction = Uuid::now_v7();
    let signed = fixture::signed(
        &f.all,
        fixture::id(&f.all["source_actors"]["human"]),
        correction.as_bytes(),
        image_correction_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    let admitted = post(
        process.address,
        "/v1/homewalk/human-image-correction-assertions",
        ADMISSION,
        &f.capabilities["review"],
        signed,
        None,
    )
    .await;
    assert_eq!(admitted.0, StatusCode::OK);
    let path = format!(
        "/v1/homewalk/source-imports/{}/image-teachings/{assertion}/corrections/{correction}",
        Uuid::from_slice(&receipt.import_id).unwrap()
    );
    if journey == Journey::Authorization {
        authorization::refusals(&f, &process, object, &path, &intent).await;
    }
    let corrected = if let Some(reader) = &frozen {
        compatibility::ordered_read_and_correction(
            &f,
            &process,
            reader,
            object,
            &path,
            journey == Journey::FrozenReadFirst,
        )
        .await
    } else {
        lost_response::reconcile(&f, &cli, &process, &path, &intent, correction).await
    };
    assert_eq!(corrected.0, StatusCode::OK);
    let result: Value = serde_json::from_slice(&corrected.1).unwrap();
    assert_eq!(result["phase"], "CORRECTION_STORED");
    assert_eq!(result["claim_status"], "PROPOSED");
    assert_eq!(result["proposer_type"], "HUMAN");
    assert_eq!(result["effects"]["target_claim_id"], original_claim);
    assert_ne!(result["effects"]["claim_id"], original_claim);
    assert_eq!(result["effects"]["object_entity_id"], object);
    assert_eq!(result["effects"]["place_entity_id"], replacement);
    if let Some(reader) = frozen.as_mut() {
        assert_eq!(
            query(&f, reader, object, false).await.0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            query(
                &f,
                reader,
                second["effects"]["object_entity_id"].as_str().unwrap(),
                false
            )
            .await
            .0,
            StatusCode::OK
        );
        let named = query_selector(
            reader.address,
            &f.capabilities["memory"],
            "object_name=blue%20field%20notebook",
            false,
        )
        .await;
        assert_eq!(
            named.0,
            StatusCode::OK,
            "uncorrected name lookup remains readable"
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&named.1).unwrap()["items"][0]["effects"]
                ["object_entity_id"],
            second["effects"]["object_entity_id"]
        );
        assert_eq!(
            query_selector(
                reader.address,
                &f.capabilities["memory"],
                "object_name=red%20camera",
                false
            )
            .await
            .0,
            StatusCode::CONFLICT
        );
        f.files.assert_redacted(&reader.stop());
    }
    assert_eq!(
        post(
            process.address,
            &path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await,
        corrected
    );
    f.files.assert_redacted(&process.stop());
    if journey == Journey::DatabaseRestart {
        admin = crate::native_startup::cold_client::restart_owned_database(admin).await;
    }
    let mut cold = f.start();
    let history = query(&f, &cold, object, true).await;
    assert_eq!(history.0, StatusCode::OK);
    let body: Value = serde_json::from_slice(&history.1).unwrap();
    assert_eq!(body["contract_version"], HISTORY);
    assert_eq!(body["items"].as_array().unwrap().len(), 1);
    let item = &body["items"][0];
    assert_eq!(item["original"]["effects"], first["effects"]);
    assert_eq!(item["original"]["initial_confidence"], 0.75);
    assert_eq!(item["corrections"].as_array().unwrap().len(), 1);
    assert_eq!(item["corrections"][0]["effects"], result["effects"]);
    assert_eq!(item["corrections"][0]["initial_confidence"], 0.0);
    assert_eq!(item["corrections"][0]["claim_status"], "PROPOSED");
    assert_eq!(item["corrections"][0]["proposer_type"], "HUMAN");
    assert_eq!(item["corrections"][0]["reason"], intent.reason);
    assert_eq!(item["current_claim_id"], result["effects"]["claim_id"]);
    assert_eq!(
        item["corrections"][0]["world_valid_time"],
        item["original"]["world_valid_time"]
    );
    assert_eq!(item["corrections"][0]["independently_observed"], false);
    let sdk = f
        .memory(
            &cli,
            &cold,
            "personal-history-query",
            &["--object-id", object],
        )
        .await;
    assert!(sdk.0, "{}", String::from_utf8_lossy(&sdk.2));
    assert_eq!(
        serde_json::from_slice::<Value>(&sdk.1).unwrap()["items"],
        body["items"]
    );
    let selected = cli.installation.0.join("corrected-original.mcap");
    let sdk = f
        .memory(
            &cli,
            &cold,
            "personal-history-evidence",
            &[
                "--object-id",
                object,
                "--assertion",
                &assertion.to_string(),
                "--output",
                selected.to_str().unwrap(),
            ],
        )
        .await;
    assert!(sdk.0, "{}", String::from_utf8_lossy(&sdk.2));
    assert_eq!(serde_json::from_slice::<Value>(&sdk.1).unwrap(), *item);
    assert_evidence(&selected, original.image.as_ref().unwrap());
    if fixture_profile == FixtureProfile::Original3def75f {
        let selected_bytes = std::fs::read(&selected).unwrap();
        assert_eq!(selected_bytes.len(), 63687);
        assert_eq!(
            sha(&selected_bytes),
            "2f369282fbbca53ee69e397408d3fa38cd9eb4e5883e72d3e4a92b77b5f77b26"
        );
    }
    assert_eq!(
        query(&f, &cold, object, false).await.0,
        StatusCode::BAD_REQUEST
    );
    for (id, hash) in retained {
        assert_eq!(
            admin
                .query_one(
                    "SELECT append_request_sha256 FROM engram.claims WHERE claim_id=$1",
                    &[&id]
                )
                .await
                .unwrap()
                .get::<_, Vec<u8>>(0),
            hash
        );
    }
    assert_eq!(
        post(
            cold.address,
            &path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await,
        corrected
    );
    // A correction to one object does not suppress a separate uncorrected object.
    assert_eq!(
        query(
            &f,
            &cold,
            second["effects"]["object_entity_id"].as_str().unwrap(),
            false
        )
        .await
        .0,
        StatusCode::OK
    );
    let named = query_selector(
        cold.address,
        &f.capabilities["memory"],
        "object_name=blue%20field%20notebook",
        false,
    )
    .await;
    assert_eq!(named.0, StatusCode::OK);
    assert_eq!(
        serde_json::from_slice::<Value>(&named.1).unwrap()["items"][0]["effects"]
            ["object_entity_id"],
        second["effects"]["object_entity_id"]
    );
    assert_eq!(
        query_selector(
            cold.address,
            &f.capabilities["memory"],
            "object_name=red%20camera",
            false
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let mut stale = intent.clone();
    stale.reason = "A different signed operation cannot reuse the superseded target.".into();
    let stale_path = signed_correction(&f, &cold, &stale).await;
    assert_eq!(
        post(
            cold.address,
            &stale_path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.claims", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        3
    );
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.memory_correction_audit", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    // An unknown SELECT policy cannot hide audit or lineage into an empty success.
    for table in ["memory_correction_audit", "claims", "claim_edges"] {
        admin.batch_execute(&format!("CREATE POLICY correction_test_hidden ON engram.{table} AS RESTRICTIVE FOR SELECT TO engram_app USING (false)")).await.unwrap();
        assert_eq!(
            query(&f, &cold, object, true).await.0,
            StatusCode::BAD_REQUEST,
            "hidden {table}"
        );
        assert_eq!(
            query(&f, &cold, object, false).await.0,
            StatusCode::BAD_REQUEST,
            "old hidden {table}"
        );
        admin
            .batch_execute(&format!(
                "DROP POLICY correction_test_hidden ON engram.{table}"
            ))
            .await
            .unwrap();
    }
    let mut next = intent.clone();
    next.target_claim_id = Uuid::parse_str(result["effects"]["claim_id"].as_str().unwrap())
        .unwrap()
        .as_bytes()
        .to_vec();
    next.correction
        .as_mut()
        .unwrap()
        .corrected_value
        .as_mut()
        .unwrap()
        .value = Some(Scalar::EntityId(
        Uuid::parse_str(first["effects"]["place_entity_id"].as_str().unwrap())
            .unwrap()
            .as_bytes()
            .to_vec(),
    ));
    next.initial_confidence = Some(0.25);
    next.reason =
        "The previous correction was mistaken; the original cabinet is the usual place.".into();
    let next_path = signed_correction(&f, &cold, &next).await;
    let second_correction = post(
        cold.address,
        &next_path,
        VERSION,
        &f.capabilities["import"],
        vec![],
        None,
    )
    .await;
    assert_eq!(second_correction.0, StatusCode::OK);
    let second_result: Value = serde_json::from_slice(&second_correction.1).unwrap();
    let chain: Value = serde_json::from_slice(&query(&f, &cold, object, true).await.1).unwrap();
    assert_eq!(
        chain["items"][0]["corrections"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        chain["items"][0]["current_claim_id"],
        second_result["effects"]["claim_id"]
    );
    assert_eq!(
        chain["items"][0]["corrections"][0]["initial_confidence"],
        0.0
    );
    assert_eq!(
        chain["items"][0]["corrections"][1]["initial_confidence"],
        0.25
    );
    assert_eq!(
        post(
            cold.address,
            &path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await,
        corrected
    );
    let consumer = if let Some(directory) = consumer_control {
        f.files.assert_redacted(&cold.stop());
        cold = f.start();
        let confirmed = f
            .memory(
                &cli,
                &cold,
                "personal-history-query",
                &["--object-id", object],
            )
            .await;
        assert!(confirmed.0 && confirmed.2.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&confirmed.1).unwrap()["items"],
            chain["items"]
        );
        Some(consumer::Consumer::prepare(
            directory.into(),
            &cli.installation.0,
            cold.address,
            original.scope.as_ref().unwrap(),
            [&f.capabilities["memory"], &f.capabilities["evidence"]],
            consumer::ReadContracts {
                source: engram_core::homewalk_source_import::SourceImportContract::Personal,
                history: true,
                bounded_evidence: fixture_profile == FixtureProfile::Bounded22ba9d8,
            },
        ))
    } else {
        None
    };
    if let Some(consumer) = &consumer {
        f.assert_read_window(consumer::PHASE_TIMEOUT * 2 + std::time::Duration::from_secs(10));
        let retained = client::inventory(&admin).await;
        consumer.checkpoint("authorized").await;
        assert_eq!(client::inventory(&admin).await, retained);
    }
    f.revoke("review").await;
    assert_eq!(
        post(
            cold.address,
            &next_path,
            VERSION,
            &f.capabilities["import"],
            vec![],
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    // Revoked writing permission does not erase independently authorized testimony.
    assert_eq!(query(&f, &cold, object, true).await.0, StatusCode::OK);
    f.revoke("evidence").await;
    let denied_path = cli.installation.0.join("denied-corrected-original.mcap");
    let denied = f
        .memory(
            &cli,
            &cold,
            "personal-history-evidence",
            &[
                "--object-id",
                object,
                "--assertion",
                &assertion.to_string(),
                "--output",
                denied_path.to_str().unwrap(),
            ],
        )
        .await;
    assert!(!denied.0);
    assert!(denied.1.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&denied.2).unwrap()["error"]["status"],
        403
    );
    assert!(!denied_path.exists());
    f.revoke("memory").await;
    assert_eq!(
        query(&f, &cold, object, true).await.0,
        StatusCode::FORBIDDEN
    );
    let denied = f
        .memory(
            &cli,
            &cold,
            "personal-history-query",
            &["--object-id", object],
        )
        .await;
    assert!(!denied.0);
    assert!(denied.1.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&denied.2).unwrap()["error"]["status"],
        403
    );
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.claims", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        4
    );
    assert_eq!(
        admin
            .query_one("SELECT count(*) FROM engram.memory_correction_audit", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        2
    );
    if let Some(consumer) = &consumer {
        let retained = client::inventory(&admin).await;
        consumer.checkpoint("revoked").await;
        f.assert_read_window(std::time::Duration::ZERO);
        assert_eq!(client::inventory(&admin).await, retained);
    }
    f.files.assert_redacted(&cold.stop());
}
