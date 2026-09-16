//! Original producer RGB plus separately signed current HUMAN decisions, real Hub.
use super::{fixture, original, request, setup, Process};
use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use engram_core::homewalk_app_inventory::decode_app_rgb_frame;
use engram_core::homewalk_image_teaching::{image_teaching_schema_registrations, VERSION};
use engram_core::proto::{
    homewalk_image_entity_intent::Decision, EvidenceReference, HomewalkHumanImageTeaching,
    HomewalkImageEntityIntent, HomewalkNamedImageEntity, HomewalkSourceImportReceipt,
    HomewalkTeachingImage, Scope, TimeInterval,
};
use engram_hub::homewalk::admission::{CapabilityKind, SourceRole};
use engram_mcap_adapter::{visit_indexed_messages, AdapterByteSha256};
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[path = "image_teaching/consumer.rs"]
mod consumer;

#[path = "image_teaching/personal.rs"]
mod personal;

async fn post(
    address: std::net::SocketAddr,
    path: &str,
    contract: &str,
    secret: &str,
    body: Vec<u8>,
    key: Option<&str>,
) -> (StatusCode, Vec<u8>) {
    let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
    let mut request = Request::post(format!("http://{address}{path}"))
        .header(
            if matches!(
                path,
                "/v1/homewalk/human-image-teaching-assertions"
                    | "/v1/homewalk/human-image-correction-assertions"
                    | "/v1/homewalk/human-image-identity-assertions"
            ) {
                "x-engram-review-capability"
            } else {
                "x-engram-import-capability"
            },
            secret,
        )
        .header("x-engram-homewalk-contract", contract);
    if !body.is_empty() {
        request = request.header("content-type", "application/x-protobuf");
    }
    if let Some(key) = key {
        request = request.header("idempotency-key", key);
    }
    let response = client
        .request(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    assert_eq!(
        response
            .headers()
            .get("cache-control")
            .and_then(|value| value.to_str().ok()),
        Some("no-store"),
        "HTTP {status}"
    );
    (
        status,
        to_bytes(Body::new(response.into_body()), 1_048_576)
            .await
            .unwrap()
            .to_vec(),
    )
}

fn teaching(
    all: &Value,
    command: &engram_core::proto::HomewalkSourceImportRequest,
    receipt: &HomewalkSourceImportReceipt,
) -> HomewalkHumanImageTeaching {
    teaching_with_source_limits(all, command, receipt, &image_source_limits())
}

fn image_source_limits() -> engram_mcap_adapter::IndexLimits {
    let mut limits = crate::native_mcap_members::index_limits();
    limits.max_file_bytes = 67_108_864;
    limits.max_record_bytes = 67_108_864;
    limits.max_schema_bytes = 16_777_216;
    limits.max_schema_records = 4096;
    limits.max_channel_records = 65_535;
    limits.max_string_bytes = 4096;
    limits.max_message_records = 1_000_000;
    limits.max_message_bytes = 67_108_864;
    limits.max_metadata_bytes = 16_777_216;
    limits.max_attachment_records = 65_536;
    limits
}

fn teaching_with_source_limits(
    all: &Value,
    command: &engram_core::proto::HomewalkSourceImportRequest,
    receipt: &HomewalkSourceImportReceipt,
    limits: &engram_mcap_adapter::IndexLimits,
) -> HomewalkHumanImageTeaching {
    let context = fixture::context(all);
    let bytes = fixture::bytes(&all["selected_member_base64"]);
    let mut image = None;
    visit_indexed_messages(
        &bytes,
        AdapterByteSha256::from_bytes(Sha256::digest(&bytes).into()),
        limits,
        |fact, wire| {
            if fact.sequence == 2 {
                let frame = decode_app_rgb_frame(wire, 67_108_864).unwrap();
                assert!(image.is_none());
                image = Some(HomewalkTeachingImage {
                    source: Some(command.source_evidence[0].clone()),
                    message_wire_sha256: Sha256::digest(wire).to_vec(),
                    header_wire_sha256: Sha256::digest(frame.header().original_wire()).to_vec(),
                    pixel_payload_sha256: frame.payload_sha256().to_vec(),
                    width: frame.width(),
                    height: frame.height(),
                });
            }
            Ok::<_, ()>(())
        },
    )
    .unwrap();
    let start = prost_types::Timestamp {
        seconds: 1_780_000_000,
        nanos: 123_456_789,
    };
    let named = |name: &str| {
        Some(HomewalkImageEntityIntent {
            decision: Some(Decision::CreateDistinct(HomewalkNamedImageEntity {
                name: name.into(),
                alias_valid_time: Some(TimeInterval {
                    start: Some(prost_types::Timestamp {
                        nanos: 123_456_000,
                        ..start
                    }),
                    end: None,
                }),
            })),
            image_point: None,
        })
    };
    HomewalkHumanImageTeaching {
        contract_version: VERSION.into(),
        scope: Some(Scope {
            tenant_id: context.tenant_id().as_bytes().to_vec(),
            site_id: context.site_id().as_bytes().to_vec(),
            purpose: context.purpose().into(),
            privacy_class: context.privacy_class() as i32,
            ..Scope::default()
        }),
        source_import_id: receipt.import_id.clone(),
        source_import_request_sha256: receipt.request_sha256.clone(),
        image,
        object: named("red camera"),
        place: named("entry cabinet"),
        world_valid_time: Some(TimeInterval {
            start: Some(start),
            end: None,
        }),
        initial_confidence: Some(0.0),
        predicate: "normal_location".into(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "original producer bytes and synthetic current HUMAN authority through configured Hub"]
async fn original_image_teaching_creates_both_canonical_endpoints_once() {
    exercise(Journey::Create).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "fresh name query through a cold configured receiver, original producer input"]
async fn original_image_teaching_is_queried_by_name_after_cold_restart() {
    exercise(Journey::Read).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "installed public memory reads recheck missing/corrupt original bytes and public current withdrawal"]
async fn original_image_teaching_reads_refuse_missing_originals_and_withdrawn_consent() {
    exercise(Journey::Refusals).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "same-name identities, explicit selection, history and atomic refusal through actual configured Hub"]
async fn original_image_teaching_preserves_same_name_identities_and_explicit_selection_history() {
    exercise(Journey::History).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "dedicated owned PostgreSQL restart and fresh installed SDK"]
async fn original_image_teaching_survives_database_process_restart() {
    exercise(Journey::DatabaseRestart).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual Entity lock wait crosses independently signed current grant expiry"]
async fn original_image_teaching_query_rechecks_consent_after_entity_lock_wait() {
    exercise(Journey::GrantExpiry).await;
}

#[derive(Clone, Copy, PartialEq)]
enum Journey {
    Create,
    Read,
    Refusals,
    History,
    DatabaseRestart,
    GrantExpiry,
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered configured-receiver, installed SDK, canonical effects, actual restart and refusal acceptance"
)]
async fn exercise(journey: Journey) {
    let consumer_control = std::env::var_os("ENGRAM_MEMORY_CONSUMER_CONTROL");
    assert!(consumer_control.is_none() || journey == Journey::History);
    let read_after_restart = journey != Journey::Create;
    let refusals = journey == Journey::Refusals;
    let cli = if read_after_restart {
        Some(
            tokio::task::spawn_blocking(super::install_cli)
                .await
                .unwrap(),
        )
    } else {
        None
    };
    let mut all = original::inputs();
    if journey == Journey::GrantExpiry {
        all["consent"] = original::consent::fixture_for_profile_with_lifetime(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
            original::consent::ORIGINAL,
            chrono::Duration::zero(),
            chrono::Duration::seconds(47),
        );
    }
    all["extra_human_event_types"] = json!([image_teaching_schema_registrations()[0].event_type]);
    let mut prepared = fixture::prepare_source_inputs_with_reference(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/homewalk/v2/rgb".into(),
            ..EvidenceReference::default()
        }),
    )
    .await;
    let mut files = original::configuration(&all, &mut prepared).await;
    let mut receiving = files.receiving();
    receiving["contract_version"] = "engram.local-homewalk-receiving/v5".into();
    receiving["image_teaching"] = json!({"entity_privacy_scope":["captured-human-teaching"]});
    files.set_receiving(&receiving);
    let manifest = files.mcap_manifest(&prepared);
    let command = request(&all, prepared.request.source_verification_event_id.clone());
    let import_secret = prepared.grants[2].secret().expose_header();
    let read_lifetime =
        std::time::Duration::from_mins(if consumer_control.is_some() { 10 } else { 5 });
    let memory = prepared
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::MemoryRead,
            read_lifetime,
        )
        .await
        .unwrap();
    let evidence = prepared
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::EvidenceRead,
            read_lifetime,
        )
        .await
        .unwrap();
    let startup = || {
        let mut command = files.command();
        command
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST", &manifest)
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &files.root)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "image-teaching-explicit-synthetic-catalog",
            );
        command
    };
    let mut process = Process::start(startup());
    let imported = post(
        process.address,
        "/v1/homewalk/source-imports",
        "engram.homewalk-source-import/v1",
        &import_secret,
        command.encode_to_vec(),
        Some("image-teaching-original"),
    )
    .await;
    assert_eq!(imported.0, StatusCode::OK, "{imported:?}");
    let receipt = HomewalkSourceImportReceipt::decode(imported.1.as_slice()).unwrap();
    assert_eq!(receipt.phase, 3);
    let intent = teaching(&all, &command, &receipt);
    let assertion = Uuid::now_v7();
    let wire = fixture::signed(
        &all,
        fixture::id(&all["source_actors"]["human"]),
        assertion.as_bytes(),
        image_teaching_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    let path = format!(
        "/v1/homewalk/source-imports/{}/image-teachings/{assertion}",
        Uuid::from_slice(&receipt.import_id).unwrap()
    );
    let first = if let Some(cli) = &cli {
        let mut unsigned = engram_core::proto::EventEnvelope::decode(wire.as_slice()).unwrap();
        unsigned.content_hash.clear();
        unsigned.signature = None;
        let result = sdk_teach(
            &cli.installation.0,
            process.address,
            &import_secret,
            &prepared.grants[3].secret().expose_header(),
            &unsigned,
            intent.scope.as_ref().unwrap(),
        )
        .await;
        assert!(result.0 && result.2.is_empty(), "{result:?}");
        (StatusCode::OK, result.1)
    } else {
        let admitted = post(
            process.address,
            "/v1/homewalk/human-image-teaching-assertions",
            "engram.homewalk-human-image-teaching-admission/v1",
            &prepared.grants[3].secret().expose_header(),
            wire,
            None,
        )
        .await;
        assert_eq!(admitted.0, StatusCode::OK, "{admitted:?}");
        post(
            process.address,
            &path,
            VERSION,
            &import_secret,
            vec![],
            None,
        )
        .await
    };
    assert_eq!(first.0, StatusCode::OK, "{first:?}");
    let output: Value = serde_json::from_slice(&first.1).unwrap();
    assert_eq!(output["phase"], "TEACHING_STORED");
    assert_eq!(output["claim_status"], "PROPOSED");
    assert_eq!(output["proposer_type"], "HUMAN");
    let effects = &output["effects"];
    let object = Uuid::parse_str(effects["object_entity_id"].as_str().unwrap()).unwrap();
    let place = Uuid::parse_str(effects["place_entity_id"].as_str().unwrap()).unwrap();
    assert_ne!(object, place);
    assert_eq!(
        post(
            process.address,
            &path,
            VERSION,
            &import_secret,
            vec![],
            None
        )
        .await,
        first
    );
    let history = if journey == Journey::History {
        extend_history(
            &all,
            process.address,
            [&import_secret, &prepared.grants[3].secret().expose_header()],
            &intent,
            effects,
        )
        .await
    } else {
        vec![]
    };
    files.assert_redacted(&process.stop());
    let fixture::Prepared {
        store,
        journal,
        directory: _originals,
        ..
    } = prepared;
    drop((store, journal));
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let retained = super::inventory(&admin).await;
    if journey == Journey::DatabaseRestart {
        admin = super::super::cold_client::restart_owned_database(admin).await;
        assert_eq!(super::inventory(&admin).await, retained);
    }
    if read_after_restart {
        let mut cold = Process::start(startup());
        if journey == Journey::GrantExpiry {
            consent_expires_during_entity_wait(
                &all,
                &admin,
                cold.address,
                &memory.secret().expose_header(),
                object,
            )
            .await;
            assert_eq!(super::inventory(&admin).await, retained);
            files.assert_redacted(&cold.stop());
            return;
        }
        let client = Client::builder(TokioExecutor::new()).build_http::<Body>();
        let request = Request::get(format!(
            "http://{}/v1/homewalk/image-teachings?object_name=red%20camera",
            cold.address
        ))
        .header(
            CapabilityKind::MemoryRead.header_name(),
            memory.secret().expose_header(),
        )
        .header("x-engram-homewalk-contract", VERSION)
        .body(Body::empty())
        .unwrap();
        let response = client.request(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(Body::new(response.into_body()), 1_048_576)
            .await
            .unwrap();
        assert_eq!(status, StatusCode::OK, "{bytes:?}");
        let read: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(read["items"].as_array().unwrap().len(), 1 + history.len());
        let teaching = &read["items"][0];
        assert_eq!(teaching["effects"], *effects);
        assert_eq!(teaching["object_name"], "red camera");
        assert_eq!(teaching["place_name"], "entry cabinet");
        assert_eq!(teaching["claim_status"], "PROPOSED");
        assert_eq!(teaching["proposer_type"], "HUMAN");
        assert_eq!(teaching["predicate"], "normal_location");
        assert_eq!(teaching["initial_confidence"], 0.0);
        assert_eq!(
            teaching["world_valid_time"]["start"],
            json!({"seconds":"1780000000", "nanos":123_456_789})
        );
        assert_eq!(
            teaching["image"]["message_wire_sha256"],
            original::consent::hex(&intent.image.as_ref().unwrap().message_wire_sha256)
        );
        assert_eq!(teaching["independently_observed"], false);
        assert_eq!(
            teaching["image"]["clocks"]["source_time"]["uncertainty_ns"],
            "18446744073709551615"
        );
        assert_eq!(
            teaching["image"]["clocks"]["session_time"]["uncertainty_ns"],
            "18446744073709551615"
        );
        let cli = cli.as_ref().unwrap();
        let sdk = sdk_query(
            &cli.installation.0,
            cold.address,
            &memory.secret().expose_header(),
            intent.scope.as_ref().unwrap(),
        )
        .await;
        assert!(sdk.0 && sdk.2.is_empty(), "{sdk:?}");
        let fresh: Value = serde_json::from_slice(&sdk.1).unwrap();
        assert_eq!(fresh["items"], read["items"]);
        let mut expected_objects = std::collections::BTreeSet::from([object.to_string()]);
        for effect in &history {
            expected_objects.insert(effect["object_entity_id"].as_str().unwrap().into());
        }
        assert_eq!(fresh["matching_object_ids"], json!(expected_objects));
        if journey == Journey::History {
            let items = fresh["items"].as_array().unwrap();
            assert_eq!(items[1]["effects"], history[0]);
            assert_eq!(items[2]["effects"], history[1]);
            assert_eq!(items[2]["object_name"], Value::Null);
            assert_eq!(items[2]["place_name"], Value::Null);
            assert_eq!(items[2]["initial_confidence"], 0.75);
            assert_eq!(items[2]["world_valid_time"]["start"]["nanos"], 123_456_790);
            assert!(items
                .iter()
                .all(|item| item["independently_observed"] == false));
        }
        let opened = sdk_evidence(
            &cli.installation.0,
            cold.address,
            [
                &memory.secret().expose_header(),
                &evidence.secret().expose_header(),
            ],
            intent.scope.as_ref().unwrap(),
            object,
            assertion,
            "teaching.mcap",
        )
        .await;
        assert!(opened.0 && opened.2.is_empty(), "{opened:?}");
        let selected: Value = serde_json::from_slice(&opened.1).unwrap();
        assert_eq!(selected, fresh["items"][0]);
        let bytes = std::fs::read(cli.installation.0.join("teaching.mcap")).unwrap();
        let mut matched = 0;
        let mut limits = crate::native_mcap_members::index_limits();
        limits.max_file_bytes = 67_108_864;
        limits.max_record_bytes = 67_108_864;
        limits.max_schema_bytes = 16_777_216;
        limits.max_message_bytes = 67_108_864;
        visit_indexed_messages(
            &bytes,
            AdapterByteSha256::from_bytes(Sha256::digest(&bytes).into()),
            &limits,
            |fact, wire| {
                if fact.data_byte_sha256.as_bytes().as_slice()
                    == intent.image.as_ref().unwrap().message_wire_sha256
                {
                    matched += 1;
                    let frame = decode_app_rgb_frame(wire, 67_108_864).unwrap();
                    assert_eq!(
                        frame.payload_sha256().as_slice(),
                        intent.image.as_ref().unwrap().pixel_payload_sha256
                    );
                    assert_eq!(
                        Sha256::digest(frame.header().original_wire()).as_slice(),
                        intent.image.as_ref().unwrap().header_wire_sha256
                    );
                }
                Ok::<_, ()>(())
            },
        )
        .unwrap();
        assert_eq!(matched, 1);
        assert_eq!(super::inventory(&admin).await, retained);
        if let Some(directory) = consumer_control {
            let consumer = consumer::Consumer::prepare(
                directory.into(),
                &cli.installation.0,
                cold.address,
                intent.scope.as_ref().unwrap(),
                [
                    &memory.secret().expose_header(),
                    &evidence.secret().expose_header(),
                ],
                consumer::ReadContracts {
                    source: engram_core::homewalk_source_import::SourceImportContract::Participant,
                    history: false,
                    bounded_evidence: false,
                },
            );
            let remaining = chrono::Duration::from_std(
                consumer::PHASE_TIMEOUT * 2 + std::time::Duration::from_secs(10),
            )
            .unwrap();
            assert!(memory.expires_at() > chrono::Utc::now() + remaining);
            assert!(evidence.expires_at() > chrono::Utc::now() + remaining);
            consumer.checkpoint("authorized").await;
            assert_eq!(super::inventory(&admin).await, retained);
            let current = sdk_query(
                &cli.installation.0,
                cold.address,
                &memory.secret().expose_header(),
                intent.scope.as_ref().unwrap(),
            )
            .await;
            assert!(current.0 && current.2.is_empty(), "{current:?}");
            original::withdraw_current(&files, &all).await;
            let after_withdrawal = super::inventory(&admin).await;
            refusal(
                &sdk_query(
                    &cli.installation.0,
                    cold.address,
                    &memory.secret().expose_header(),
                    intent.scope.as_ref().unwrap(),
                )
                .await,
                403,
            );
            refusal(
                &sdk_evidence(
                    &cli.installation.0,
                    cold.address,
                    [
                        &memory.secret().expose_header(),
                        &evidence.secret().expose_header(),
                    ],
                    intent.scope.as_ref().unwrap(),
                    object,
                    assertion,
                    "consumer-denied.mcap",
                )
                .await,
                403,
            );
            assert!(!cli.installation.0.join("consumer-denied.mcap").exists());
            consumer.checkpoint("withdrawn").await;
            assert!(memory.expires_at() > chrono::Utc::now());
            assert!(evidence.expires_at() > chrono::Utc::now());
            assert_eq!(super::inventory(&admin).await, after_withdrawal);
        }
        if refusals {
            let original_path = files.root.join("document-10.bin");
            let held = files.root.join("held-teaching-original.mcap");
            std::fs::rename(&original_path, &held).unwrap();
            let missing = sdk_query(
                &cli.installation.0,
                cold.address,
                &memory.secret().expose_header(),
                intent.scope.as_ref().unwrap(),
            )
            .await;
            std::fs::rename(&held, &original_path).unwrap();
            refusal(&missing, 503);
            let original_bytes = std::fs::read(&original_path).unwrap();
            let mut corrupt = original_bytes.clone();
            corrupt[0] ^= 1;
            std::fs::write(&original_path, corrupt).unwrap();
            let changed = sdk_query(
                &cli.installation.0,
                cold.address,
                &memory.secret().expose_header(),
                intent.scope.as_ref().unwrap(),
            )
            .await;
            std::fs::write(&original_path, original_bytes).unwrap();
            refusal(&changed, 403);
            assert_eq!(super::inventory(&admin).await, retained);
            // Deliberate catalog corruption only in this owned disposable DB.
            // The public query must not recreate a removed immutable binding.
            let event = Uuid::from_slice(&command.source_evidence[0].event_id).unwrap();
            admin.execute("CREATE TEMP TABLE image_catalog_fault_backup AS SELECT * FROM engram.event_mcap_evidence_references WHERE event_id=$1 AND reference_ordinal=0", &[&event]).await.unwrap();
            admin
                .batch_execute("SET session_replication_role=replica")
                .await
                .unwrap();
            assert_eq!(admin.execute("DELETE FROM engram.event_mcap_evidence_references WHERE event_id=$1 AND reference_ordinal=0", &[&event]).await.unwrap(), 1);
            admin
                .batch_execute("SET session_replication_role=origin")
                .await
                .unwrap();
            let missing_binding = super::inventory(&admin).await;
            // Existing catalog owner reports an absent required row as storage
            // unavailable (503); the read may neither repair it nor return facts.
            refusal(
                &sdk_query(
                    &cli.installation.0,
                    cold.address,
                    &memory.secret().expose_header(),
                    intent.scope.as_ref().unwrap(),
                )
                .await,
                503,
            );
            assert_eq!(super::inventory(&admin).await, missing_binding);
            admin.batch_execute("SET session_replication_role=replica; INSERT INTO engram.event_mcap_evidence_references SELECT * FROM image_catalog_fault_backup; SET session_replication_role=origin").await.unwrap();
            assert_eq!(super::inventory(&admin).await, retained);
            let restored = sdk_query(
                &cli.installation.0,
                cold.address,
                &memory.secret().expose_header(),
                intent.scope.as_ref().unwrap(),
            )
            .await;
            assert!(restored.0 && restored.2.is_empty(), "{restored:?}");
            assert_eq!(
                serde_json::from_slice::<Value>(&restored.1).unwrap()["items"],
                fresh["items"]
            );
            let claim = Uuid::parse_str(effects["claim_id"].as_str().unwrap()).unwrap();
            for (selection, damage, restore, id, status) in [
                (
                    "SELECT * FROM engram.homewalk_identity_evidence WHERE source_event_id=$1 AND reference_ordinal=0",
                    "DELETE FROM engram.homewalk_identity_evidence WHERE source_event_id=$1 AND reference_ordinal=0",
                    "INSERT INTO engram.homewalk_identity_evidence SELECT * FROM image_teaching_state_backup",
                    event,
                    403,
                ),
                (
                    "SELECT * FROM engram.claims WHERE claim_id=$1",
                    "UPDATE engram.claims SET initial_confidence=0.75 WHERE claim_id=$1",
                    "UPDATE engram.claims c SET initial_confidence=b.initial_confidence FROM image_teaching_state_backup b WHERE c.claim_id=b.claim_id",
                    claim,
                    409,
                ),
                (
                    "SELECT * FROM engram.claim_edges WHERE from_claim_id=$1",
                    "DELETE FROM engram.claim_edges WHERE from_claim_id=$1",
                    "INSERT INTO engram.claim_edges SELECT * FROM image_teaching_state_backup",
                    claim,
                    409,
                ),
            ] {
                admin.execute(&format!("CREATE TEMP TABLE image_teaching_state_backup AS {selection}"), &[&id]).await.unwrap();
                // Corrupt only this owned disposable DB; the actual reader keeps
                // its normal role, triggers and canonical authorization checks.
                admin.batch_execute("SET session_replication_role=replica").await.unwrap();
                assert_eq!(admin.execute(damage, &[&id]).await.unwrap(), 1);
                admin.batch_execute("SET session_replication_role=origin").await.unwrap();
                let damaged = super::inventory(&admin).await;
                assert_ne!(damaged, retained);
                refusal(
                    &sdk_query(&cli.installation.0, cold.address,
                        &memory.secret().expose_header(), intent.scope.as_ref().unwrap()).await,
                    status,
                );
                assert_eq!(super::inventory(&admin).await, damaged);
                admin.batch_execute("SET session_replication_role=replica").await.unwrap();
                assert_eq!(admin.execute(restore, &[]).await.unwrap(), 1);
                admin.batch_execute("SET session_replication_role=origin; DROP TABLE image_teaching_state_backup").await.unwrap();
                assert_eq!(super::inventory(&admin).await, retained);
                let restored = sdk_query(&cli.installation.0, cold.address,
                    &memory.secret().expose_header(), intent.scope.as_ref().unwrap()).await;
                assert!(restored.0 && restored.2.is_empty(), "{restored:?}");
                assert_eq!(serde_json::from_slice::<Value>(&restored.1).unwrap()["items"], fresh["items"]);
            }
            original::withdraw_current(&files, &all).await;
            let after_withdrawal = super::inventory(&admin).await;
            refusal(
                &sdk_query(
                    &cli.installation.0,
                    cold.address,
                    &memory.secret().expose_header(),
                    intent.scope.as_ref().unwrap(),
                )
                .await,
                403,
            );
            refusal(
                &sdk_evidence(
                    &cli.installation.0,
                    cold.address,
                    [
                        &memory.secret().expose_header(),
                        &evidence.secret().expose_header(),
                    ],
                    intent.scope.as_ref().unwrap(),
                    object,
                    assertion,
                    "denied.mcap",
                )
                .await,
                403,
            );
            assert!(!cli.installation.0.join("denied.mcap").exists());
            assert_eq!(
                post(cold.address, &path, VERSION, &import_secret, vec![], None)
                    .await
                    .0,
                StatusCode::FORBIDDEN
            );
            assert_eq!(super::inventory(&admin).await, after_withdrawal);
        }
        files.assert_redacted(&cold.stop());
    }
    let rows = admin.query("SELECT entity_id,entity_type FROM engram.entities WHERE entity_id=ANY($1) ORDER BY entity_type", &[&vec![object,place]]).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<_, String>(1), "OBJECT_INSTANCE");
    assert_eq!(rows[1].get::<_, String>(1), "PLACE");
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.entity_aliases), (SELECT count(*) FROM engram.beliefs_current)", &[]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        if journey == Journey::History {
            (3, 4, 0)
        } else {
            (1, 2, 0)
        }
    );
}

async fn consent_expires_during_entity_wait(
    all: &Value,
    admin: &tokio_postgres::Client,
    address: std::net::SocketAddr,
    secret: &str,
    object: Uuid,
) {
    let enrollment: Value =
        serde_json::from_str(all["consent"]["enrollment_utf8"].as_str().unwrap()).unwrap();
    let corpus: Value =
        serde_json::from_slice(&original::consent::bytes(&enrollment["corpus"])).unwrap();
    let deadline = chrono::DateTime::parse_from_rfc3339(
        corpus["consents"][1]["expires_at_utc"].as_str().unwrap(),
    )
    .unwrap()
    .with_timezone(&chrono::Utc);
    let ready: bool = admin
        .query_one(
            "SELECT clock_timestamp() < $1::timestamptz-interval '4 seconds'",
            &[&deadline],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        ready,
        "synthetic setup must finish before the grant-expiry race window"
    );
    let mut blocker = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let tx = blocker.transaction().await.unwrap();
    let blocker_pid: i32 = tx
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    tx.query_one(
        "SELECT entity_id FROM engram.entities WHERE entity_id=$1 FOR UPDATE",
        &[&object],
    )
    .await
    .unwrap();
    admin
        .query_one(
            "SELECT pg_sleep(GREATEST(0,EXTRACT(EPOCH FROM $1::timestamptz-clock_timestamp())-4))",
            &[&deadline],
        )
        .await
        .unwrap();
    let request = Request::get(format!(
        "http://{address}/v1/homewalk/image-teachings?object_id={object}"
    ))
    .header(CapabilityKind::MemoryRead.header_name(), secret)
    .header("x-engram-homewalk-contract", VERSION)
    .body(Body::empty())
    .unwrap();
    let pending = tokio::spawn(async move {
        Client::builder(TokioExecutor::new())
            .build_http::<Body>()
            .request(request)
            .await
            .unwrap()
    });
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let waiting: bool = admin.query_one("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND $1=ANY(pg_blocking_pids(pid)))", &[&blocker_pid])
                .await.unwrap().get(0);
            if waiting { break; }
            assert!(!pending.is_finished(), "query must reach the actual held Entity lock");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }).await.expect("observe the actual Entity lock wait before current consent expires");
    let before: bool = admin
        .query_one("SELECT clock_timestamp() < $1::timestamptz", &[&deadline])
        .await
        .unwrap()
        .get(0);
    assert!(
        before,
        "query must wait on the Entity while the current grant is valid"
    );
    admin.query_one("SELECT pg_sleep(GREATEST(0,EXTRACT(EPOCH FROM $1::timestamptz-clock_timestamp()))+0.05)", &[&deadline])
        .await.unwrap();
    assert!(!pending.is_finished());
    tx.rollback().await.unwrap();
    let response = tokio::time::timeout(std::time::Duration::from_secs(10), pending)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        response.status(),
        StatusCode::FORBIDDEN,
        "expired current consent must not return teaching facts after an Entity lock wait"
    );
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body = to_bytes(Body::new(response.into_body()), 1_048_576)
        .await
        .unwrap();
    engram_core::proto::HomewalkFailure::decode(body.as_ref()).unwrap();
}

async fn extend_history(
    all: &Value,
    address: std::net::SocketAddr,
    credentials: [&str; 2],
    original: &HomewalkHumanImageTeaching,
    first: &Value,
) -> Vec<Value> {
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut effects = Vec::new();
    for select in [false, true] {
        let mut intent = original.clone();
        if select {
            intent.object.as_mut().unwrap().decision = Some(Decision::SelectExistingEntityId(
                Uuid::parse_str(first["object_entity_id"].as_str().unwrap())
                    .unwrap()
                    .as_bytes()
                    .to_vec(),
            ));
            intent.place.as_mut().unwrap().decision = Some(Decision::SelectExistingEntityId(
                Uuid::parse_str(first["place_entity_id"].as_str().unwrap())
                    .unwrap()
                    .as_bytes()
                    .to_vec(),
            ));
            intent
                .world_valid_time
                .as_mut()
                .unwrap()
                .start
                .as_mut()
                .unwrap()
                .nanos += 1;
            intent.initial_confidence = Some(0.75);
        }
        let path = admit_intent(all, address, credentials[1], &intent).await;
        let (first_response, concurrent_retry) = tokio::join!(
            post(address, &path, VERSION, credentials[0], vec![], None),
            post(address, &path, VERSION, credentials[0], vec![], None)
        );
        assert_eq!(first_response.0, StatusCode::OK, "{first_response:?}");
        assert_eq!(concurrent_retry, first_response);
        let value: Value = serde_json::from_slice(&first_response.1).unwrap();
        let result = value["effects"].clone();
        assert_ne!(result["claim_id"], first["claim_id"]);
        if select {
            assert_eq!(result["object_entity_id"], first["object_entity_id"]);
            assert_eq!(result["place_entity_id"], first["place_entity_id"]);
            assert!(result["object_alias_id"].is_null() && result["place_alias_id"].is_null());
        } else {
            assert_ne!(result["object_entity_id"], first["object_entity_id"]);
            assert_ne!(result["place_entity_id"], first["place_entity_id"]);
        }
        effects.push(result);
    }
    for invalid in [
        "wrong-kind",
        "unknown-entity",
        "dimensions",
        "message-hash",
        "source-event",
    ] {
        let mut intent = original.clone();
        match invalid {
            "wrong-kind" => {
                intent.place.as_mut().unwrap().decision = Some(Decision::SelectExistingEntityId(
                    Uuid::parse_str(first["object_entity_id"].as_str().unwrap())
                        .unwrap()
                        .as_bytes()
                        .to_vec(),
                ));
            }
            "unknown-entity" => {
                intent.place.as_mut().unwrap().decision = Some(Decision::SelectExistingEntityId(
                    Uuid::now_v7().as_bytes().to_vec(),
                ));
            }
            "dimensions" => intent.image.as_mut().unwrap().width += 1,
            "message-hash" => intent.image.as_mut().unwrap().message_wire_sha256[0] ^= 1,
            "source-event" => {
                intent
                    .image
                    .as_mut()
                    .unwrap()
                    .source
                    .as_mut()
                    .unwrap()
                    .event_id = Uuid::now_v7().as_bytes().to_vec();
            }
            _ => unreachable!(),
        }
        let path = admit_intent(all, address, credentials[1], &intent).await;
        let before = super::inventory(&admin).await;
        let refused = post(address, &path, VERSION, credentials[0], vec![], None).await;
        assert_eq!(refused.0, StatusCode::FORBIDDEN, "{invalid}: {refused:?}");
        // Source admission is retained, but a refused consume may not leave an
        // orphan Entity, alias, Claim, evidence normalization or effect tuple.
        assert_eq!(super::inventory(&admin).await, before, "{invalid}");
    }
    effects
}

async fn admit_intent(
    all: &Value,
    address: std::net::SocketAddr,
    review: &str,
    intent: &HomewalkHumanImageTeaching,
) -> String {
    let assertion = Uuid::now_v7();
    let wire = fixture::signed(
        all,
        fixture::id(&all["source_actors"]["human"]),
        assertion.as_bytes(),
        image_teaching_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    let admitted = post(
        address,
        "/v1/homewalk/human-image-teaching-assertions",
        "engram.homewalk-human-image-teaching-admission/v1",
        review,
        wire,
        None,
    )
    .await;
    assert_eq!(admitted.0, StatusCode::OK, "{admitted:?}");
    format!(
        "/v1/homewalk/source-imports/{}/image-teachings/{assertion}",
        Uuid::from_slice(&intent.source_import_id).unwrap()
    )
}

async fn sdk_evidence(
    directory: &std::path::Path,
    address: std::net::SocketAddr,
    credentials: [&str; 2],
    scope: &Scope,
    object: Uuid,
    assertion: Uuid,
    output: &str,
) -> (bool, Vec<u8>, Vec<u8>) {
    let scope_file = directory.join("memory-scope.pb");
    std::fs::write(&scope_file, scope.encode_to_vec()).unwrap();
    let mut command = std::process::Command::new(directory.join("venv/bin/engram-memory"));
    command
        .env_clear()
        .current_dir(directory)
        .args(["evidence", "--api", &format!("http://{address}"), "--scope"])
        .arg(scope_file)
        .args([
            "--object-id",
            &object.to_string(),
            "--assertion",
            &assertion.to_string(),
            "--output",
        ])
        .arg(directory.join(output));
    let secrets = credentials.map(str::to_owned);
    let input = serde_json::to_vec(
        &json!({"memory_capability":secrets[0], "evidence_capability":secrets[1]}),
    )
    .unwrap();
    tokio::task::spawn_blocking(move || {
        super::super::client::run_private_command(command, &input, &[&secrets[0], &secrets[1]])
    })
    .await
    .unwrap()
}

async fn sdk_query(
    directory: &std::path::Path,
    address: std::net::SocketAddr,
    memory: &str,
    scope: &Scope,
) -> (bool, Vec<u8>, Vec<u8>) {
    let scope_file = directory.join("memory-scope.pb");
    std::fs::write(&scope_file, scope.encode_to_vec()).unwrap();
    let mut command = std::process::Command::new(directory.join("venv/bin/engram-memory"));
    command
        .env_clear()
        .current_dir(directory)
        .args(["query", "--api", &format!("http://{address}"), "--scope"])
        .arg(scope_file)
        .args(["--object-name", "red camera"]);
    let memory = memory.to_owned();
    let input = serde_json::to_vec(&json!({"memory_capability":memory})).unwrap();
    tokio::task::spawn_blocking(move || {
        super::super::client::run_private_command(command, &input, &[&memory])
    })
    .await
    .unwrap()
}

fn refusal(result: &(bool, Vec<u8>, Vec<u8>), status: u16) {
    assert!(!result.0 && result.1.is_empty(), "{result:?}");
    let error = &serde_json::from_slice::<Value>(&result.2).unwrap()["error"];
    assert_eq!(error["code"], "REMOTE_FAILURE");
    assert_eq!(error["status"], status);
    assert_eq!(error["outcome_unknown"], false);
    assert!(error["failure"].is_object());
}

async fn sdk_teach(
    directory: &std::path::Path,
    address: std::net::SocketAddr,
    import: &str,
    review: &str,
    event: &engram_core::proto::EventEnvelope,
    scope: &Scope,
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut command = std::process::Command::new(directory.join("venv/bin/python"));
    command.env_clear().current_dir(directory).args(["-I", "-c", r"
import json,sys
from uuid import UUID
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from engram.crypto import admit_event_wire,sign,SigningKeyRecord,KeyValidity
from engram.homewalk_image_teaching import decode_human_image_teaching
from engram.homewalk_image_teaching_client import admit_image_teaching,consume_image_teaching
from engram.v1.common_pb2 import Scope
v=json.load(sys.stdin)
event=admit_event_wire(bytes.fromhex(v['unsigned_wire']))
key=SigningKeyRecord(Ed25519PrivateKey.from_private_bytes(bytes.fromhex(v['seed'])),KeyValidity(1700000000,0,1900000000,0))
wire=sign(event,key).wire
scope=Scope.FromString(bytes.fromhex(v['scope']))
receipt=admit_image_teaching(v['api'],v['review'],wire,scope).report
assert receipt['disposition']=='ACCEPTED'
assert admit_image_teaching(v['api'],v['review'],wire,scope).report['disposition']=='DUPLICATE'
intent=decode_human_image_teaching(event.event.payload.value)
result=consume_image_teaching(v['api'],v['import'],str(UUID(bytes=intent.source_import_id)),receipt['eventId'])
sys.stdout.buffer.write(result.original_json)
"]);
    let (import, review) = (import.to_owned(), review.to_owned());
    let actor = Uuid::from_slice(&event.source_actor_id).unwrap();
    let seed = original::consent::hex(&fixture::key(actor).to_bytes());
    let input = serde_json::to_vec(&json!({"api":format!("http://{address}"),"import":import,"review":review,
        "scope":original::consent::hex(&scope.encode_to_vec()),"unsigned_wire":original::consent::hex(&event.encode_to_vec()),"seed":seed})).unwrap();
    tokio::task::spawn_blocking(move || {
        super::super::client::run_private_command(command, &input, &[&import, &review, &seed])
    })
    .await
    .unwrap()
}
