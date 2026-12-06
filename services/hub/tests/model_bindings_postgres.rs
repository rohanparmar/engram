use ed25519_dalek::SigningKey;
use engram_core::event::SchemaAdmission;
use engram_core::model_binding::{model_binding_schema_registration, BINDING_VERSION};
use engram_core::proto::{
    EventEnvelope, HomewalkModelBinding, ModelCapability, ModelManifest, PrivacyClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::homewalk::model_bindings::{LocalModelBindingContext, LocalModelBindingStore};
use prost::Message;
use sha2::{Digest, Sha256};
use tokio_postgres::NoTls;
use uuid::Uuid;

fn id(suffix: &str) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix}")).unwrap()
}
fn profile(registrar: Uuid, role: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "contract_version":"engram.local-model-registrar/v1", "admission_scope":"local-development-only",
        "tenant_id":id("000000000002"), "site_id":id("000000000003"),
        "registrar_actor_id":registrar, "registrar_actor_type":role,
        "purpose":"fixture", "privacy_class":"PRIVACY_CLASS_SITE_INTERNAL"
    })).unwrap()
}
fn key(actor: Uuid) -> SigningKey {
    let mut digest = Sha256::new();
    digest.update(b"ENGRAM PUBLIC SYNTHETIC MODEL BINDING TEST SEED");
    digest.update(actor.as_bytes());
    SigningKey::from_bytes(&digest.finalize().into())
}
fn policy(registrar: Uuid, model: Uuid) -> SourceAdmissionPolicySnapshot {
    use std::fmt::Write;
    let mut body: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let mut sources = Vec::new();
    for actor in [registrar, model] {
        let mut public_key = String::new();
        for byte in key(actor).verifying_key().as_bytes() {
            write!(&mut public_key, "{byte:02x}").unwrap();
        }
        // Deliberately allow both at the crypto policy layer: owner role checks
        // must still prohibit MODEL self-registration.
        sources.push(serde_json::json!({"tenant_id":id("000000000002").simple().to_string(),
            "site_id":id("000000000003").simple().to_string(),"source_actor_id":actor.simple().to_string(),
            "allowed_event_types":["engram.homewalk.candidate.assessed","engram.homewalk.candidates.proposed","engram.homewalk.model.binding.recorded"],
            "keys":[{"public_key":public_key,"not_before":{"seconds":1_700_000_000,"nanos":0},
                "not_after":{"seconds":1_900_000_000,"nanos":0},"lifecycle":"ACTIVE"}]}));
    }
    sources.sort_by_key(|source| source["source_actor_id"].as_str().unwrap().to_owned());
    body["sources"] = serde_json::json!(sources);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}
fn binding(model: Uuid) -> HomewalkModelBinding {
    HomewalkModelBinding {
        contract_version: BINDING_VERSION.into(),
        proposing_actor_id: model.as_bytes().to_vec(),
        manifest: Some(ModelManifest {
            model_id: id("000000000099").as_bytes().to_vec(),
            version: "synthetic-v1".into(),
            provider: "synthetic-test-only".into(),
            capabilities: vec![ModelCapability::ClaimProposal as i32],
            modalities: vec!["image".into()],
            serving_protocol: "recorded-fixture".into(),
            structured_output_supported: true,
            allowed_privacy_classes: vec![PrivacyClass::SiteInternal as i32],
            license: "NOASSERTION-fixture".into(),
            weight_location: "fixture:non-executable".into(),
            allowed_roles: vec!["proposer".into()],
            content_hash: vec![7; 32],
            ..ModelManifest::default()
        }),
    }
}
fn signed(
    actor: Uuid,
    payload: &impl Message,
    registration: engram_core::event::EventSchemaRegistration<'_>,
) -> Vec<u8> {
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_id = Uuid::now_v7().as_bytes().to_vec();
    event.source_actor_id = actor.as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.causal_parent_ids.clear();
    event.evidence_refs.clear();
    event.content_hash.clear();
    event.signature = None;
    event.privacy_class = PrivacyClass::SiteInternal as i32;
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: payload.encode_to_vec(),
    });
    let registrations = [registration];
    let wire = event.encode_to_vec();
    let unsigned = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&wire)
        .unwrap();
    sign(
        &unsigned,
        &SigningKeyRecord::new(
            &key(actor),
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}
async fn admin_and_actors() -> (tokio_postgres::Client, Uuid, Uuid) {
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    let registrar = Uuid::now_v7();
    let model = Uuid::now_v7();
    for (actor, role) in [(registrar, "SERVICE"), (model, "MODEL")] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&id("000000000002"),&id("000000000003"),&actor,&role]).await.unwrap();
    }
    (admin, registrar, model)
}

#[test]
fn local_registrar_requires_explicit_role_and_closed_configuration() {
    let actor = id("000000000004");
    assert!(LocalModelBindingContext::decode_profile(&profile(actor, "SERVICE")).is_ok());
    for role in ["MODEL", "BRIDGE", "ROBOT", ""] {
        assert!(LocalModelBindingContext::decode_profile(&profile(actor, role)).is_err());
    }
    let mut body: serde_json::Value = serde_json::from_slice(&profile(actor, "HUMAN")).unwrap();
    body["allow_model_self_registration"] = serde_json::json!(true);
    assert!(LocalModelBindingContext::decode_profile(&serde_json::to_vec(&body).unwrap()).is_err());
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn model_binding_is_exact_immutable_and_cold_retryable_without_claims() {
    let (admin, registrar, model) = admin_and_actors().await;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let open = || {
        LocalModelBindingStore::open_local_candidate(
            &database,
            LocalModelBindingContext::decode_profile(&profile(registrar, "SERVICE")).unwrap(),
            policy(registrar, model),
        )
    };
    let mut store = open().await.unwrap();
    let wire = signed(
        registrar,
        &binding(model),
        model_binding_schema_registration(),
    );
    let first = store.register_exact(&wire).await.unwrap();
    drop(store);
    let mut store = open().await.unwrap();
    assert_eq!(store.register_exact(&wire).await.unwrap(), first);
    assert!(store
        .register_exact(&signed(
            model,
            &binding(model),
            model_binding_schema_registration()
        ))
        .await
        .is_err());
    let mut conflict = binding(model);
    conflict.manifest.as_mut().unwrap().content_hash = vec![8; 32];
    assert!(store
        .register_exact(&signed(
            registrar,
            &conflict,
            model_binding_schema_registration()
        ))
        .await
        .is_err());
    // Database is itself a machine-contract seam: conflict must not leave an
    // orphan canonical Event/outbox, and registration never creates Claims.
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_model_bindings), (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.claims)",&[]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (1, 1, 0)
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn model_binding_configured_service_cannot_mask_immutable_model_actor() {
    use engram_hub::homewalk::model_bindings::ModelBindingError;
    let (admin, registrar, model) = admin_and_actors().await;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    // The claimed SERVICE registrar and signed source UUID agree. Only the
    // authoritative Actor row says MODEL; no actor-ID mismatch masks this check.
    let context = LocalModelBindingContext::decode_profile(&profile(model, "SERVICE")).unwrap();
    let wire = signed(model, &binding(model), model_binding_schema_registration());
    let registrations = [model_binding_schema_registration()];
    let admitted = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&wire)
        .unwrap();
    let allowed = policy(registrar, model);
    assert!(allowed.evaluate(admitted).is_ok());
    assert!(matches!(
        LocalModelBindingStore::open_local_candidate(&database, context, allowed).await,
        Err(ModelBindingError::Denied)
    ));
    assert_eq!(effect_counts(&admin).await, (0, 0, 0, 0));
    let profiles: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.homewalk_model_registrar_profiles",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(profiles, 0);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn model_binding_concurrent_exact_retry_ignores_restrictive_session_defaults() {
    let (admin, registrar, model) = admin_and_actors().await;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    for (isolation, option) in [
        ("repeatable-read", "repeatable%5C%20read"),
        ("serializable", "serializable"),
    ] {
        let database = format!("{database}?options=-c%20default_transaction_isolation%3D{option}");
        let open = || {
            LocalModelBindingStore::open_local_candidate(
                &database,
                LocalModelBindingContext::decode_profile(&profile(registrar, "SERVICE")).unwrap(),
                policy(registrar, model),
            )
        };
        let mut left_store = open().await.unwrap();
        let mut right_store = open().await.unwrap();
        let mut payload = binding(model);
        payload.manifest.as_mut().unwrap().version = isolation.into();
        let manifest = payload.manifest.as_ref().unwrap();
        let lock_key = format!(
            "engram.homewalk-model-binding/v1:{}:{}:{}:{}",
            id("000000000002"),
            id("000000000003"),
            Uuid::from_slice(&manifest.model_id).unwrap(),
            manifest.version
        );
        admin
            .query_one(
                "SELECT pg_advisory_lock(hashtextextended($1,0))",
                &[&lock_key],
            )
            .await
            .unwrap();
        let wire = signed(registrar, &payload, model_binding_schema_registration());
        let repeated = wire.clone();
        let left = tokio::spawn(async move { left_store.register_exact(&wire).await });
        let right = tokio::spawn(async move { right_store.register_exact(&repeated).await });
        // Observe both actual DB waiters before release: both have established
        // snapshots, so a stale second snapshot cannot hide behind scheduling.
        let waiting = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            loop {
                let count: i64 = admin
                    .query_one(
                        "SELECT count(*) FROM pg_locks AS locks
                    JOIN pg_stat_activity AS activity ON activity.pid=locks.pid
                    WHERE activity.datname=current_database() AND locks.locktype='advisory'
                    AND NOT locks.granted",
                        &[],
                    )
                    .await
                    .unwrap()
                    .get(0);
                if count == 2 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await;
        admin
            .query_one(
                "SELECT pg_advisory_unlock(hashtextextended($1,0))",
                &[&lock_key],
            )
            .await
            .unwrap();
        waiting.expect("two DB-observed concurrent registration waiters");
        let left = left.await.unwrap();
        let right = right.await.unwrap();
        assert!(
            left.is_ok() && right.is_ok(),
            "{isolation}: left={left:?}, right={right:?}"
        );
        assert_eq!(
            left.unwrap(),
            right.unwrap(),
            "{isolation}: exact historical receipt"
        );
    }
    assert_eq!(effect_counts(&admin).await, (2, 2, 2, 0));
}

fn golden(kind: &str) -> Vec<u8> {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "golden" && c["kind"] == kind)
        .unwrap();
    case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}
fn batch() -> engram_core::proto::HomewalkCandidateBatch {
    use engram_core::proto::{homewalk_operation, HomewalkOperation};
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
    ))
    .unwrap();
    let hex = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "candidate_batch")
        .unwrap()["wire_hex"]
        .as_str()
        .unwrap();
    let bytes: Vec<u8> = hex
        .as_bytes()
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect();
    let Some(homewalk_operation::Body::CandidateBatch(mut batch)) =
        HomewalkOperation::decode(bytes.as_slice()).unwrap().body
    else {
        panic!("batch fixture")
    };
    batch.model_artifacts[0].artifact.as_mut().unwrap().version = "synthetic-v1".into();
    batch.model_artifacts[0]
        .artifact
        .as_mut()
        .unwrap()
        .content_hash = vec![7; 32];
    batch
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn model_binding_resolves_exact_admitted_model_provenance_without_effects() {
    use engram_core::homewalk_admission::{
        candidate_assessment_schema_registration, candidate_batch_schema_registration,
    };
    use engram_hub::homewalk::admission::CapabilityKind;
    let (admin, registrar, model) = admin_and_actors().await;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut store = LocalModelBindingStore::open_local_candidate(
        &database,
        LocalModelBindingContext::decode_profile(&profile(registrar, "SERVICE")).unwrap(),
        policy(registrar, model),
    )
    .await
    .unwrap();
    let registered = store
        .register_exact(&signed(
            registrar,
            &binding(model),
            model_binding_schema_registration(),
        ))
        .await
        .unwrap();
    let (mut ledger, grant) = source_store(&database, registrar, model).await;
    let batch = batch();
    let batch_wire = signed(model, &batch, candidate_batch_schema_registration());
    ledger
        .append_source(grant.secret(), CapabilityKind::Import, &batch_wire)
        .await
        .unwrap();
    let assessment = assessment_for(&batch_wire, &batch, &registered);
    let assessment_wire = signed(
        model,
        &assessment,
        candidate_assessment_schema_registration(),
    );
    ledger
        .append_source(grant.secret(), CapabilityKind::Import, &assessment_wire)
        .await
        .unwrap();
    let event_id = Uuid::from_slice(
        &EventEnvelope::decode(assessment_wire.as_slice())
            .unwrap()
            .event_id,
    )
    .unwrap();
    let resolved = store.resolve(event_id).await.unwrap();
    assert_eq!(resolved.registration(), &registered);
    assert_eq!(resolved.provenance().content_hash().as_bytes(), &[7; 32]);
    assert_eq!(resolved.provenance().prompt_hash().as_bytes(), &[3; 32]);
    assert_eq!(resolved.provenance().input_hash().as_bytes(), &[0x22; 32]);
    assert_mixed_original_registry_sources_resolve_cold(&admin, registrar, model, &registered)
        .await;
    assert_unattributed_assessment_is_denied(
        &admin,
        &mut store,
        registrar,
        model,
        &assessment,
        event_id,
    )
    .await;
    assert_receipt_corruption_is_independently_denied(
        &admin,
        &mut store,
        event_id,
        &[
            event_id,
            Uuid::from_slice(&assessment.candidate_batch_event_id).unwrap(),
            registered.binding_event_id,
        ],
    )
    .await;
    assert_assessment_mismatches_are_denied(
        &mut store,
        &mut ledger,
        &grant,
        model,
        &batch,
        &assessment,
    )
    .await;
    assert_corrupt_index_and_current_policy_are_independently_denied(
        &admin,
        &mut store,
        event_id,
        &registered,
    )
    .await;
}

async fn assert_mixed_original_registry_sources_resolve_cold(
    admin: &tokio_postgres::Client,
    registrar: Uuid,
    model: Uuid,
    registered: &engram_hub::homewalk::model_bindings::ModelBindingReceipt,
) {
    use engram_core::homewalk_admission::{
        candidate_assessment_schema_registration, candidate_batch_schema_registration,
    };
    use engram_hub::homewalk::admission::CapabilityKind;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (mut sources, grant) = source_store(&database, registrar, model).await;
    // Original5/original5 is exercised by the caller. Each other combination
    // must preserve both genuine original receipts, not reconstruct all as9.
    for (batch_v2, assessment_v2) in [(false, true), (true, false), (true, true)] {
        let batch = batch();
        let batch_wire = signed(model, &batch, candidate_batch_schema_registration());
        let assessment = assessment_for(&batch_wire, &batch, registered);
        let assessment_wire = signed(
            model,
            &assessment,
            candidate_assessment_schema_registration(),
        );
        for (wire, v2) in [(&batch_wire, batch_v2), (&assessment_wire, assessment_v2)] {
            if v2 {
                sources
                    .append_reviewed_source(grant.secret(), CapabilityKind::Import, wire)
                    .await
                    .unwrap();
            } else {
                sources
                    .append_source(grant.secret(), CapabilityKind::Import, wire)
                    .await
                    .unwrap();
            }
        }
        let assessment_id = Uuid::from_slice(
            &EventEnvelope::decode(assessment_wire.as_slice())
                .unwrap()
                .event_id,
        )
        .unwrap();
        let batch_id = Uuid::from_slice(&assessment.candidate_batch_event_id).unwrap();
        let before = effect_counts(admin).await;
        let mut cold = LocalModelBindingStore::open_local_candidate(
            &database,
            LocalModelBindingContext::decode_profile(&profile(registrar, "SERVICE")).unwrap(),
            policy(registrar, model),
        )
        .await
        .unwrap();
        let resolved = cold.resolve(assessment_id).await.unwrap_or_else(|error| {
            panic!("exact source registries batch_v2={batch_v2}, assessment_v2={assessment_v2}: {error}")
        });
        assert_eq!(resolved.registration(), registered);
        assert_eq!(resolved.provenance().content_hash().as_bytes(), &[7; 32]);
        assert_eq!(
            effect_counts(admin).await,
            before,
            "read-only resolver effects"
        );
        assert_receipt_corruption_is_independently_denied(
            admin,
            &mut cold,
            assessment_id,
            &[assessment_id, batch_id],
        )
        .await;
    }
}

async fn assert_assessment_mismatches_are_denied(
    store: &mut LocalModelBindingStore,
    ledger: &mut engram_hub::homewalk::admission::HomewalkAdmissionStore<'_>,
    grant: &engram_hub::homewalk::admission::IssuedCapability,
    model: Uuid,
    batch: &engram_core::proto::HomewalkCandidateBatch,
    assessment: &engram_core::proto::HomewalkCandidateAssessment,
) {
    use engram_core::homewalk_admission::{
        candidate_assessment_schema_registration, candidate_batch_schema_registration,
    };
    use engram_hub::homewalk::admission::CapabilityKind;
    for mutation in 0..7 {
        let mut changed = assessment.clone();
        match mutation {
            0 => changed.canonical_model_id = Uuid::now_v7().as_bytes().to_vec(),
            1 => changed.proposer_version.push('x'),
            2 => changed.model_binding_event_id = Uuid::now_v7().as_bytes().to_vec(),
            3 => changed.candidate_sha256[0] ^= 1,
            4 => changed.candidate_batch_sha256[0] ^= 1,
            5 | 6 => {
                let mut changed_batch = batch.clone();
                let artifact = changed_batch.model_artifacts[0].artifact.as_mut().unwrap();
                if mutation == 5 {
                    artifact.content_hash[0] ^= 1;
                } else {
                    artifact.version.push('x');
                }
                let wire = signed(model, &changed_batch, candidate_batch_schema_registration());
                ledger
                    .append_source(grant.secret(), CapabilityKind::Import, &wire)
                    .await
                    .unwrap();
                changed.candidate_batch_event_id =
                    EventEnvelope::decode(wire.as_slice()).unwrap().event_id;
                changed.candidate_batch_sha256 =
                    Sha256::digest(changed_batch.encode_to_vec()).to_vec();
            }
            _ => unreachable!(),
        }
        let wire = signed(model, &changed, candidate_assessment_schema_registration());
        ledger
            .append_source(grant.secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap();
        let changed_id =
            Uuid::from_slice(&EventEnvelope::decode(wire.as_slice()).unwrap().event_id).unwrap();
        assert!(
            store.resolve(changed_id).await.is_err(),
            "mutation {mutation}"
        );
    }
}

async fn assert_corrupt_index_and_current_policy_are_independently_denied(
    admin: &tokio_postgres::Client,
    store: &mut LocalModelBindingStore,
    event_id: Uuid,
    registered: &engram_hub::homewalk::model_bindings::ModelBindingReceipt,
) {
    let before = effect_counts(admin).await;
    // Admin corruption is fixture-only. Restore the index before testing policy
    // so removing the current-policy check would actually break this test.
    admin.batch_execute("ALTER TABLE engram.homewalk_model_bindings DISABLE TRIGGER USER;
        UPDATE engram.homewalk_model_bindings SET manifest_wire_sha256=decode(repeat('00',32),'hex');
        ALTER TABLE engram.homewalk_model_bindings ENABLE TRIGGER USER").await.unwrap();
    assert!(store.resolve(event_id).await.is_err());
    admin
        .batch_execute("ALTER TABLE engram.homewalk_model_bindings DISABLE TRIGGER USER")
        .await
        .unwrap();
    admin
        .execute(
            "UPDATE engram.homewalk_model_bindings SET manifest_wire_sha256=$1 WHERE event_id=$2",
            &[
                &registered.manifest_wire_sha256.as_slice(),
                &registered.binding_event_id,
            ],
        )
        .await
        .unwrap();
    admin
        .batch_execute("ALTER TABLE engram.homewalk_model_bindings ENABLE TRIGGER USER")
        .await
        .unwrap();
    assert!(store.resolve(event_id).await.is_ok());
    admin
        .batch_execute(
            "ALTER TABLE engram.site_event_local_policy DISABLE TRIGGER USER;
        UPDATE engram.site_event_local_policy SET purpose_scope=ARRAY['hidden'];
        ALTER TABLE engram.site_event_local_policy ENABLE TRIGGER USER",
        )
        .await
        .unwrap();
    assert!(store.resolve(event_id).await.is_err());
    assert_eq!(effect_counts(admin).await, before);
    assert_eq!(before.3, 0);
}

async fn assert_unattributed_assessment_is_denied(
    admin: &tokio_postgres::Client,
    store: &mut LocalModelBindingStore,
    registrar: Uuid,
    model: Uuid,
    assessment: &engram_core::proto::HomewalkCandidateAssessment,
    attributed_id: Uuid,
) {
    use engram_core::homewalk_admission::{
        candidate_assessment_schema_registration, source_schema_registrations,
    };
    use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let mut legacy = SiteEventLedger::open_local_candidate(
        &database,
        SiteEventContext::new(id("000000000002"), id("000000000003"), registrar, "fixture")
            .unwrap(),
        source_schema_registrations(),
        policy(registrar, model),
    )
    .await
    .unwrap();
    let wire = signed(
        model,
        assessment,
        candidate_assessment_schema_registration(),
    );
    let receipt = legacy.append_local_candidate_batch(&[&wire]).await.unwrap();
    assert!(matches!(
        receipt.results[0].disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let legacy_id =
        Uuid::from_slice(&EventEnvelope::decode(wire.as_slice()).unwrap().event_id).unwrap();
    let before = effect_counts(admin).await;
    assert!(store.resolve(legacy_id).await.is_err());
    assert!(store.resolve(attributed_id).await.is_ok());
    assert_eq!(effect_counts(admin).await, before);
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.homewalk_source_admissions WHERE event_id=$1",
            &[&legacy_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0, "resolver must not adopt the valid legacy Event");
}

async fn assert_receipt_corruption_is_independently_denied(
    admin: &tokio_postgres::Client,
    store: &mut LocalModelBindingStore,
    assessment_id: Uuid,
    retained_ids: &[Uuid],
) {
    let before = effect_counts(admin).await;
    for retained_id in retained_ids {
        for (column, byte) in [
            ("schema_receipt", 1),
            ("integrity_receipt", 1),
            ("source_policy_receipt", 33),
        ] {
            let original: Vec<u8> = admin
                .query_one(
                    &format!(
                        "SELECT {column} FROM engram.event_admission_records WHERE event_id=$1"
                    ),
                    &[retained_id],
                )
                .await
                .unwrap()
                .get(0);
            let mut corrupted = original.clone();
            corrupted[byte] ^= 1;
            // Synthetic admin corruption keeps database byte-length/hash
            // constraints valid and changes exactly one retained receipt.
            admin
                .batch_execute("ALTER TABLE engram.event_admission_records DISABLE TRIGGER USER")
                .await
                .unwrap();
            let update =
                format!("UPDATE engram.event_admission_records SET {column}=$1 WHERE event_id=$2");
            admin
                .execute(&update, &[&corrupted, retained_id])
                .await
                .unwrap();
            admin
                .batch_execute("ALTER TABLE engram.event_admission_records ENABLE TRIGGER USER")
                .await
                .unwrap();
            let denied = store.resolve(assessment_id).await.is_err();
            admin
                .batch_execute("ALTER TABLE engram.event_admission_records DISABLE TRIGGER USER")
                .await
                .unwrap();
            admin
                .execute(&update, &[&original, retained_id])
                .await
                .unwrap();
            admin
                .batch_execute("ALTER TABLE engram.event_admission_records ENABLE TRIGGER USER")
                .await
                .unwrap();
            assert!(denied, "{column} on {retained_id}");
            assert!(
                store.resolve(assessment_id).await.is_ok(),
                "restored {column} on {retained_id}"
            );
        }
    }
    assert_eq!(effect_counts(admin).await, before);
}

fn assessment_for(
    batch_wire: &[u8],
    batch: &engram_core::proto::HomewalkCandidateBatch,
    registered: &engram_hub::homewalk::model_bindings::ModelBindingReceipt,
) -> engram_core::proto::HomewalkCandidateAssessment {
    let mut assessment =
        engram_core::proto::HomewalkCandidateAssessment::decode(golden("assessment").as_slice())
            .unwrap();
    assessment.candidate_batch_event_id = EventEnvelope::decode(batch_wire).unwrap().event_id;
    assessment.candidate_batch_sha256 = Sha256::digest(batch.encode_to_vec()).to_vec();
    assessment.candidate_sha256 = Sha256::digest(batch.candidates[0].encode_to_vec()).to_vec();
    assessment
        .external_candidate_id
        .clone_from(&batch.candidates[0].external_candidate_id);
    assessment.model_binding_event_id = registered.binding_event_id.as_bytes().to_vec();
    assessment.canonical_model_id = registered.model_id.as_bytes().to_vec();
    assessment
        .proposer_version
        .clone_from(&registered.proposer_version);
    assessment
}

async fn effect_counts(admin: &tokio_postgres::Client) -> (i64, i64, i64, i64) {
    let row = admin
        .query_one(
            "SELECT (SELECT count(*) FROM engram.events),
        (SELECT count(*) FROM engram.event_admission_records),
        (SELECT count(*) FROM engram.event_projection_outbox),(SELECT count(*) FROM engram.claims)",
            &[],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2), row.get(3))
}

async fn source_store(
    database: &str,
    registrar: Uuid,
    model: Uuid,
) -> (
    engram_hub::homewalk::admission::HomewalkAdmissionStore<'static>,
    engram_hub::homewalk::admission::IssuedCapability,
) {
    use engram_core::homewalk_admission::source_schema_registrations;
    use engram_hub::homewalk::admission::{
        CapabilityKind, HomewalkAdmissionStore, LocalHomewalkContext, SourceRole,
    };
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        database,
        LocalHomewalkContext::new(
            id("000000000002"),
            id("000000000003"),
            registrar,
            "fixture",
            "synthetic-homewalk",
            PrivacyClass::SiteInternal,
            &[],
        )
        .unwrap(),
        source_schema_registrations(),
        policy(registrar, model),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            model,
            SourceRole::Model,
            CapabilityKind::Import,
            std::time::Duration::from_hours(1),
        )
        .await
        .unwrap();
    (store, grant)
}
