use std::collections::BTreeMap;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    ExactTimestamp, ModelId, Predicate, PrivacyClass, ProposerVersion, ScopeId, Sha256Digest,
    WorldValidInterval,
};
use engram_core::entity::{ActorId, EntityId, EventId, ScopeValue, SiteId};
use engram_core::event::{
    evidence_object_schema_registration, model_proposal_run_schema_registration, SchemaAdmission,
    MODEL_PROPOSAL_RUN_EVENT_TYPE, MODEL_PROPOSAL_RUN_SCHEMA_VERSION, MODEL_PROPOSAL_RUN_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, HybridLogicalClock, PrivacyClass as ProtoPrivacyClass,
    RetentionClass as ProtoRetentionClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::events::{SiteEventContext, SiteEventLedger};
use engram_hub::proposals::{
    ExpectedModelRun, ProposalAppendStatus, ProposalDomainPolicy, ProposalIngestContext,
    ProposalRequestContract, ProposalRunCandidate, ProposalRunDisposition, ProposalStore,
    ProposalStoreError,
};
use prost::Message;
use prost_types::{value::Kind, Any, Struct, Timestamp, Value};
use serde_json::json;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const GOLDEN_POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");
const RECORDED_BATCH: &[u8] =
    include_bytes!("../../../tests/fixtures/model/smolvlm-red-mug-proposal.json");
const DOMAIN_POLICY: &[u8] =
    include_bytes!("../../../config/model-proposals/draft-m4-007-domain-policy.json");

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const EVIDENCE_ACTOR_ID: &str = "01989abc-0000-7000-8000-000000000004";
const EVIDENCE_EVENT_ID: &str = "01989abc-0000-7000-8000-000000000001";
const EVIDENCE_ID: &str = "01989abc-0000-7000-8000-00000000000a";
const MODEL_ACTOR_ID: &str = "01989abc-0000-7000-8000-00000000000c";
const MODEL_EVENT_ID: &str = "01989abc-0000-7000-8000-00000000000d";
const MODEL_REGISTRY_ID: &str = "01989abc-0000-7000-8000-00000000000e";
const SUBJECT_ID: &str = "01989abc-0000-7000-8000-00000000000f";
const OBJECT_ID: &str = "01989abc-0000-7000-8000-000000000010";
const PURPOSE: &str = "fixture";

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn model_proposal_ingest_atomically_appends_event_claim_and_exact_evidence() {
    let (database_url, admin_url) = database_urls();
    seed_evidence(&database_url, &admin_url).await;
    let context = proposal_context();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run("PROPOSED", "visual-relation-demo"),
        context.clone(),
        &proposal_policy(),
    )
    .expect("proposal candidate");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let first = store.ingest(&candidate).await.expect("proposal commits");
    let retry = store
        .ingest(&candidate)
        .await
        .expect("exact retry commits no effect");

    assert_eq!(first.status(), ProposalAppendStatus::Accepted);
    assert_eq!(retry.status(), ProposalAppendStatus::Duplicate);
    assert_eq!(first.disposition(), ProposalRunDisposition::Proposed);
    assert_eq!(first.claim_ids().len(), 1);
    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events WHERE event_id = $1),
                (SELECT count(*) FROM engram.claims WHERE source_event_id = $1 AND status = 'PROPOSED'),
                (SELECT count(*) FROM engram.claim_edges
                  WHERE source_event_id = $1
                    AND target_event_id = $2
                    AND target_evidence_reference_ordinal = 1
                    AND edge_kind = 'DERIVED_FROM'),
                (SELECT count(*) FROM engram.beliefs_current),
                (SELECT metadata->>'domain_policy_epoch'
                   FROM engram.claims WHERE source_event_id = $1),
                (SELECT metadata->>'domain_policy_sha256'
                   FROM engram.claims WHERE source_event_id = $1)",
            &[&uuid(MODEL_EVENT_ID), &uuid(EVIDENCE_EVENT_ID)],
        )
        .await
        .expect("durable proposal counts");
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 1);
    assert_eq!(row.get::<_, i64>(2), 1);
    assert_eq!(row.get::<_, i64>(3), 0);
    assert_eq!(row.get::<_, String>(4), "1");
    assert_eq!(row.get::<_, String>(5), hex(proposal_policy().sha256()));
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn out_of_domain_proposal_persists_quarantine_event_without_claim_or_belief() {
    let (database_url, admin_url) = database_urls();
    seed_evidence(&database_url, &admin_url).await;
    let context = proposal_context();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run("QUARANTINED_CALIBRATION_DOMAIN", "outside-domain"),
        context.clone(),
        &proposal_policy(),
    )
    .expect("quarantine candidate");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let receipt = store
        .ingest(&candidate)
        .await
        .expect("quarantine Event commits");

    assert_eq!(receipt.status(), ProposalAppendStatus::Accepted);
    assert_eq!(
        receipt.disposition(),
        ProposalRunDisposition::QuarantinedCalibrationDomain
    );
    assert!(receipt.claim_ids().is_empty());
    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events WHERE event_id = $1),
                (SELECT count(*) FROM engram.claims WHERE source_event_id = $1),
                (SELECT count(*) FROM engram.claim_edges WHERE source_event_id = $1),
                (SELECT count(*) FROM engram.beliefs_current)",
            &[&uuid(MODEL_EVENT_ID)],
        )
        .await
        .expect("durable quarantine counts");
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 0);
    assert_eq!(row.get::<_, i64>(2), 0);
    assert_eq!(row.get::<_, i64>(3), 0);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn proposal_rejects_evidence_object_outside_the_trusted_privacy_domain() {
    let (database_url, admin_url) = database_urls();
    seed_evidence_with_actor_and_object_privacy(
        &database_url,
        &admin_url,
        "MODEL",
        "SITE_INTERNAL",
        true,
    )
    .await;
    let context = proposal_context();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run("PROPOSED", "visual-relation-demo"),
        context.clone(),
        &proposal_policy(),
    )
    .expect("proposal candidate");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let error = store
        .ingest(&candidate)
        .await
        .expect_err("Evidence-object privacy mismatch must fail closed");
    assert_eq!(error, ProposalStoreError::InvalidRequest);
    assert_no_model_effect(&admin_url).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn proposal_rejects_non_model_actor_without_durable_effect() {
    let (database_url, admin_url) = database_urls();
    seed_evidence_with_actor_and_object_privacy(
        &database_url,
        &admin_url,
        "SERVICE",
        "SENSITIVE_PERSONAL",
        true,
    )
    .await;
    let context = proposal_context();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run("PROPOSED", "visual-relation-demo"),
        context.clone(),
        &proposal_policy(),
    )
    .expect("proposal candidate");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let error = store
        .ingest(&candidate)
        .await
        .expect_err("non-MODEL actor must fail closed");
    assert_eq!(error, ProposalStoreError::InvalidRequest);
    assert_no_model_effect(&admin_url).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn proposal_store_rejects_a_conflicting_caller_domain_policy() {
    let (database_url, admin_url) = database_urls();
    seed_evidence(&database_url, &admin_url).await;
    let context = proposal_context();
    let caller_policy = caller_permissive_policy();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run_for_policy("PROPOSED", "outside-domain", &caller_policy),
        context.clone(),
        &caller_policy,
    )
    .expect("caller policy admits the candidate before the durable boundary");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens with its own policy snapshot");

    let error = store
        .ingest(&candidate)
        .await
        .expect_err("durable store must independently reject caller policy expansion");
    assert_eq!(error, ProposalStoreError::InvalidRequest);
    assert_no_model_effect(&admin_url).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn proposal_rejects_a_missing_exact_evidence_reference() {
    let (database_url, admin_url) = database_urls();
    seed_evidence_with_actor_and_object_privacy(
        &database_url,
        &admin_url,
        "MODEL",
        "SENSITIVE_PERSONAL",
        false,
    )
    .await;
    let context = proposal_context();
    let candidate = ProposalRunCandidate::decode(
        signed_model_run("PROPOSED", "visual-relation-demo"),
        context.clone(),
        &proposal_policy(),
    )
    .expect("proposal candidate");
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let error = store
        .ingest(&candidate)
        .await
        .expect_err("missing exact Evidence ordinal must fail closed");
    assert_eq!(error, ProposalStoreError::NotFound);
    assert_no_model_effect(&admin_url).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn proposal_receipt_reports_partial_event_completion_as_accepted() {
    let (database_url, admin_url) = database_urls();
    seed_evidence(&database_url, &admin_url).await;
    let exact_event_wire = signed_model_run("PROPOSED", "visual-relation-demo");
    let registry = [model_proposal_run_schema_registration()];
    let event_context = SiteEventContext::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(MODEL_ACTOR_ID),
        PURPOSE,
    )
    .expect("model Event context");
    let mut event_ledger = SiteEventLedger::open_local_candidate(
        &database_url,
        event_context,
        &registry,
        model_source_policy(),
    )
    .await
    .expect("model Event ledger opens");
    event_ledger
        .append_local_candidate_batch(&[&exact_event_wire])
        .await
        .expect("model Event pre-exists without Claim or edge");

    let context = proposal_context();
    let candidate =
        ProposalRunCandidate::decode(exact_event_wire, context.clone(), &proposal_policy())
            .expect("proposal candidate");
    let mut store = ProposalStore::open_local_candidate(
        &database_url,
        context,
        &registry,
        model_source_policy(),
        proposal_policy(),
    )
    .await
    .expect("proposal store opens");

    let completion = store
        .ingest(&candidate)
        .await
        .expect("partial aggregate completes atomically");
    let retry = store
        .ingest(&candidate)
        .await
        .expect("completed aggregate replays exactly");
    assert_eq!(completion.status(), ProposalAppendStatus::Accepted);
    assert_eq!(retry.status(), ProposalAppendStatus::Duplicate);

    let admin = connect(&admin_url).await;
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events WHERE event_id = $1),
                (SELECT count(*) FROM engram.claims WHERE source_event_id = $1),
                (SELECT count(*) FROM engram.claim_edges WHERE source_event_id = $1)",
            &[&uuid(MODEL_EVENT_ID)],
        )
        .await
        .expect("completed aggregate counts");
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 1);
    assert_eq!(row.get::<_, i64>(2), 1);
}

async fn assert_no_model_effect(admin_url: &str) {
    let admin = connect(admin_url).await;
    let row = admin
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events WHERE event_id = $1),
                (SELECT count(*) FROM engram.claims WHERE source_event_id = $1),
                (SELECT count(*) FROM engram.claim_edges WHERE source_event_id = $1),
                (SELECT count(*) FROM engram.beliefs_current)",
            &[&uuid(MODEL_EVENT_ID)],
        )
        .await
        .expect("absence of model effects");
    assert_eq!(row.get::<_, i64>(0), 0);
    assert_eq!(row.get::<_, i64>(1), 0);
    assert_eq!(row.get::<_, i64>(2), 0);
    assert_eq!(row.get::<_, i64>(3), 0);
}

async fn seed_evidence(database_url: &str, admin_url: &str) {
    seed_evidence_with_actor_and_object_privacy(
        database_url,
        admin_url,
        "MODEL",
        "SENSITIVE_PERSONAL",
        true,
    )
    .await;
}

async fn seed_evidence_with_actor_and_object_privacy(
    database_url: &str,
    admin_url: &str,
    actor_type: &str,
    evidence_privacy: &str,
    include_reference: bool,
) {
    let registry = [evidence_object_schema_registration()];
    let context = SiteEventContext::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(EVIDENCE_ACTOR_ID),
        PURPOSE,
    )
    .expect("evidence context");
    let mut ledger = SiteEventLedger::open_local_candidate(
        database_url,
        context,
        &registry,
        model_source_policy(),
    )
    .await
    .expect("evidence ledger opens");
    ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .expect("golden Evidence Event appends");

    let mut admin = connect(admin_url).await;
    let transaction = admin.transaction().await.expect("seed transaction");
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &MODEL_ACTOR_ID, &PURPOSE],
        )
        .await
        .expect("seed Scope context");
    seed_model_actor_and_entities(&transaction, actor_type).await;
    seed_mcap_evidence_object(&transaction, evidence_privacy).await;
    if include_reference {
        seed_mcap_evidence_reference(&transaction).await;
    }
    transaction.commit().await.expect("seed commits");
}

async fn seed_model_actor_and_entities(
    transaction: &tokio_postgres::Transaction<'_>,
    actor_type: &str,
) {
    transaction
        .execute(
            "INSERT INTO engram.actors (
                actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
             ) VALUES ($1, $2, $3, $4, 'Proposal model', ARRAY[$5])",
            &[
                &uuid(MODEL_ACTOR_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &actor_type,
                &PURPOSE,
            ],
        )
        .await
        .expect("model actor");
    for (entity_id, name) in [(SUBJECT_ID, "subject"), (OBJECT_ID, "object")] {
        transaction
            .execute(
                "INSERT INTO engram.entities (
                    entity_id, tenant_id, site_id, entity_type, canonical_name,
                    status, privacy_scope, purpose_scope
                 ) VALUES ($1, $2, $3, 'OBJECT', $4, 'ACTIVE', ARRAY['SENSITIVE_PERSONAL'], ARRAY[$5])",
                &[
                    &uuid(entity_id),
                    &uuid(TENANT_ID),
                    &uuid(SITE_ID),
                    &name,
                    &PURPOSE,
                ],
            )
            .await
            .expect("proposal entity");
    }
}

async fn seed_mcap_evidence_object(
    transaction: &tokio_postgres::Transaction<'_>,
    evidence_privacy: &str,
) {
    transaction
        .execute(
            "INSERT INTO engram.evidence_objects (
                evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size,
                sha256, created_at, retention_class, privacy_class, source_actor_id,
                purpose_scope
             ) VALUES (
                $1, $2, $3, 'MCAP', 'mcap://fixture/audio', 'application/mcap', 0,
                decode(repeat('11', 32), 'hex'), to_timestamp(1785853800),
                'TASK_WINDOW', $4::text::engram.privacy_class, $5, ARRAY[$6]
             )",
            &[
                &uuid(EVIDENCE_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &evidence_privacy,
                &uuid(EVIDENCE_ACTOR_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("MCAP Evidence object");
    transaction
        .execute(
            "INSERT INTO engram.mcap_catalogs (
                tenant_id, site_id, evidence_id, evidence_kind, file_bytes,
                content_sha256, catalog_sha256, locator_kind, local_root_id,
                relative_path, selector_profile, schema_count, channel_count,
                message_count, metadata_count, purpose_scope
             ) VALUES (
                $1, $2, $3, 'MCAP', 0, decode(repeat('11', 32), 'hex'),
                decode(repeat('22', 32), 'hex'), 'LOCAL', 'fixture', 'audio.mcap',
                'mcap-log-time-channel-order-half-open-v0', 0, 0, 0, 0, ARRAY[$4]
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(EVIDENCE_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("empty MCAP catalog");
}

async fn seed_mcap_evidence_reference(transaction: &tokio_postgres::Transaction<'_>) {
    transaction
        .execute(
            "INSERT INTO engram.event_mcap_evidence_references (
                tenant_id, site_id, event_id, reference_ordinal, evidence_id,
                selector_profile, channel_or_topic, time_mode, purpose_scope
             ) VALUES (
                $1, $2, $3, 1, $4, 'mcap-log-time-channel-order-half-open-v0',
                '/microphone/front/audio', 'ALL', ARRAY[$5]
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(EVIDENCE_EVENT_ID),
                &uuid(EVIDENCE_ID),
                &PURPOSE,
            ],
        )
        .await
        .expect("exact Event Evidence reference");
}

fn proposal_context() -> ProposalIngestContext {
    ProposalIngestContext::new(
        scope_id(TENANT_ID),
        site_id(SITE_ID),
        actor_id(MODEL_ACTOR_ID),
        ScopeValue::new(PURPOSE).unwrap(),
        PrivacyClass::SensitivePersonal,
        WorldValidInterval::new(
            ExactTimestamp::new(1_785_853_800, 123_456_789).unwrap(),
            None,
        )
        .unwrap(),
        ProposalRequestContract::new(
            event_id(EVIDENCE_EVENT_ID),
            1,
            Sha256Digest::from_bytes(hex_bytes(
                "5bf166ae90f19b88c42c995280d2c290d3452eef854d4e3e6929196a218edcf5",
            )),
            vec![entity_id(SUBJECT_ID), entity_id(OBJECT_ID)],
            vec![Predicate::new("supports").unwrap()],
            ExpectedModelRun::new(
                model_id(MODEL_REGISTRY_ID),
                "smolvlm-local".to_owned(),
                ProposerVersion::new("72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567")
                    .unwrap(),
                Sha256Digest::from_bytes(hex_bytes(
                    "9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "bae0f351abe07886e863f27200dd5a97fd33b444c17ef228662579462db52adb",
                )),
                Sha256Digest::from_bytes(hex_bytes(
                    "7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59",
                )),
            )
            .unwrap(),
        )
        .unwrap(),
    )
}

fn proposal_policy() -> ProposalDomainPolicy {
    ProposalDomainPolicy::compile(DOMAIN_POLICY.to_vec().into_boxed_slice()).unwrap()
}

fn caller_permissive_policy() -> ProposalDomainPolicy {
    ProposalDomainPolicy::compile(
        br#"{
          "profile":"engram.model-proposal-domain-policy/v1",
          "status":"draft-candidate-not-approved",
          "policy_epoch":999,
          "calibration_domains":["outside-domain"],
          "privacy_classes":["SENSITIVE_PERSONAL"]
        }"#
        .to_vec()
        .into_boxed_slice(),
    )
    .unwrap()
}

fn signed_model_run(disposition: &str, calibration_domain: &str) -> Vec<u8> {
    let policy = proposal_policy();
    signed_model_run_for_policy(disposition, calibration_domain, &policy)
}

fn signed_model_run_for_policy(
    disposition: &str,
    calibration_domain: &str,
    policy: &ProposalDomainPolicy,
) -> Vec<u8> {
    let batch = proposal_batch();
    let policy_epoch = policy.policy_epoch().to_string();
    let policy_sha256 = hex(policy.sha256());
    let payload = Struct {
        fields: BTreeMap::from([
            string_value("contract_version", "engram.model-proposal-run/v1"),
            string_value("proposal_batch_json", &batch),
            string_value("calibration_domain", calibration_domain),
            string_value("domain_policy_epoch", &policy_epoch),
            string_value("domain_policy_sha256", &policy_sha256),
            string_value("serving_runtime", "llama.cpp-b10567"),
            string_value("prompt_template_id", "vlm-claim-proposals-v1"),
            string_value("sampling_parameters_json", r#"{"temperature":0}"#),
            string_value("latency_us", "125000"),
            string_value("cost_microusd", "0"),
            string_value("prompt_tokens", "128"),
            string_value("completion_tokens", "32"),
            string_value("media_units", "1"),
            string_value("cache_status", "MISS"),
            string_value("safety_filters_json", r#"{"enabled":true}"#),
            string_value("disposition", disposition),
        ]),
    };
    let envelope = EventEnvelope {
        event_id: uuid(MODEL_EVENT_ID).as_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).as_bytes().to_vec(),
        site_id: uuid(SITE_ID).as_bytes().to_vec(),
        source_actor_id: uuid(MODEL_ACTOR_ID).as_bytes().to_vec(),
        robot_id: vec![],
        robot_boot_id: vec![],
        source_sequence: None,
        observed_at: Some(Timestamp {
            seconds: 1_785_853_803,
            nanos: 0,
        }),
        recorded_at: Some(Timestamp {
            seconds: 1_785_853_804,
            nanos: 0,
        }),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: 1_785_853_803_000,
            logical_counter: 0,
            node_id: b"model-proposer".to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: MODEL_PROPOSAL_RUN_EVENT_TYPE.to_owned(),
        schema_version: MODEL_PROPOSAL_RUN_SCHEMA_VERSION.to_owned(),
        payload: Some(Any {
            type_url: MODEL_PROPOSAL_RUN_TYPE_URL.to_owned(),
            value: payload.encode_to_vec(),
        }),
        causal_parent_ids: vec![uuid(EVIDENCE_EVENT_ID).as_bytes().to_vec()],
        evidence_refs: vec![],
        trace_id: vec![0x44; 16],
        content_hash: vec![],
        signature: None,
        privacy_class: ProtoPrivacyClass::SensitivePersonal as i32,
        retention_class: ProtoRetentionClass::AuditRequired as i32,
    };
    let registrations = [model_proposal_run_schema_registration()];
    let unsigned = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&envelope.encode_to_vec())
        .unwrap();
    let key = model_signing_key();
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap();
    sign(&unsigned, &SigningKeyRecord::new(&key, validity))
        .unwrap()
        .wire()
        .to_vec()
}

fn proposal_batch() -> String {
    let mut batch: serde_json::Value = serde_json::from_slice(RECORDED_BATCH).unwrap();
    batch["source_event_id"] = EVIDENCE_EVENT_ID.into();
    batch["evidence_reference_ordinal"] = 1.into();
    batch["model_registry_id"] = MODEL_REGISTRY_ID.into();
    batch["claims"][0]["subject_entity_id"] = SUBJECT_ID.into();
    batch["claims"][0]["object_entity_id"] = OBJECT_ID.into();
    batch["output_sha256"] = output_sha256(&batch["claims"]).into();
    serde_json::to_string(&batch).unwrap()
}

fn model_source_policy() -> SourceAdmissionPolicySnapshot {
    let public_key = model_signing_key().verifying_key().to_bytes();
    let mut policy: serde_json::Value = serde_json::from_slice(GOLDEN_POLICY).unwrap();
    policy["sources"].as_array_mut().unwrap().push(json!({
        "tenant_id": uuid(TENANT_ID).simple().to_string(),
        "site_id": uuid(SITE_ID).simple().to_string(),
        "source_actor_id": uuid(MODEL_ACTOR_ID).simple().to_string(),
        "allowed_event_types": [MODEL_PROPOSAL_RUN_EVENT_TYPE],
        "keys": [{
            "public_key": hex(&public_key),
            "not_before": {"seconds": 1_700_000_000_i64, "nanos": 0},
            "not_after": {"seconds": 1_900_000_000_i64, "nanos": 0},
            "lifecycle": "ACTIVE"
        }]
    }));
    source_policy(&serde_json::to_vec(&policy).unwrap())
}

fn model_signing_key() -> SigningKey {
    SigningKey::from_bytes(&[0x2a; 32])
}

fn source_policy(bytes: &[u8]) -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(bytes.to_vec().into_boxed_slice()).unwrap()
}

fn database_urls() -> (String, String) {
    (
        std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").expect("database URL"),
        std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").expect("admin URL"),
    )
}

async fn connect(database_url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls).await.unwrap();
    let task = tokio::spawn(connection);
    drop(task);
    client
}

fn output_sha256(claims: &serde_json::Value) -> String {
    use sha2::{Digest, Sha256};
    let claims = claims.as_array().unwrap();
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-output/v1\0");
    hasher.update(u64::try_from(claims.len()).unwrap().to_be_bytes());
    for claim in claims {
        hasher.update(uuid(claim["subject_entity_id"].as_str().unwrap()).as_bytes());
        let predicate = claim["predicate"].as_str().unwrap();
        hasher.update(u64::try_from(predicate.len()).unwrap().to_be_bytes());
        hasher.update(predicate.as_bytes());
        hasher.update(uuid(claim["object_entity_id"].as_str().unwrap()).as_bytes());
        hasher.update(
            u32::try_from(claim["confidence_ppm"].as_u64().unwrap())
                .unwrap()
                .to_be_bytes(),
        );
        hasher.update(0_u64.to_be_bytes());
        for axis in ["x_min_ppm", "y_min_ppm", "x_max_ppm", "y_max_ppm"] {
            hasher.update(
                u32::try_from(claim["evidence_region"][axis].as_u64().unwrap())
                    .unwrap()
                    .to_be_bytes(),
            );
        }
    }
    hex(&hasher.finalize())
}

fn string_value(key: &str, value: &str) -> (String, Value) {
    (
        key.to_owned(),
        Value {
            kind: Some(Kind::StringValue(value.to_owned())),
        },
    )
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}
fn scope_id(value: &str) -> ScopeId {
    ScopeId::from_bytes(*uuid(value).as_bytes()).unwrap()
}
fn site_id(value: &str) -> SiteId {
    SiteId::from_bytes(*uuid(value).as_bytes()).unwrap()
}
fn actor_id(value: &str) -> ActorId {
    ActorId::from_bytes(*uuid(value).as_bytes()).unwrap()
}
fn event_id(value: &str) -> EventId {
    EventId::from_bytes(*uuid(value).as_bytes()).unwrap()
}
fn entity_id(value: &str) -> EntityId {
    EntityId::from_bytes(*uuid(value).as_bytes()).unwrap()
}
fn model_id(value: &str) -> ModelId {
    ModelId::from_bytes(*uuid(value).as_bytes()).unwrap()
}

fn hex_bytes(value: &str) -> [u8; 32] {
    let mut output = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        output[index] = u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), 16).unwrap();
    }
    output
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").unwrap();
    }
    output
}
