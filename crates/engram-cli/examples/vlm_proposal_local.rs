//! Recorded `SmolVLM` proposal trace for the disposable localhost MVP.

#[path = "support/mvp_source_policy.rs"]
mod mvp_source_policy;

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    ExactTimestamp, ModelId, Predicate, PrivacyClass, ProposerVersion, ScopeId, Sha256Digest,
    WorldValidInterval,
};
use engram_core::entity::{ActorId, EntityId, EventId, ScopeValue, SiteId};
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration,
    model_proposal_run_schema_registration, SchemaAdmission, EVIDENCE_OBJECT_EVENT_TYPE,
    EVIDENCE_OBJECT_SCHEMA_VERSION, EVIDENCE_OBJECT_TYPE_URL, MODEL_PROPOSAL_RUN_EVENT_TYPE,
    MODEL_PROPOSAL_RUN_SCHEMA_VERSION, MODEL_PROPOSAL_RUN_TYPE_URL,
};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, HybridLogicalClock,
    PrivacyClass as ProtoPrivacyClass, RetentionClass as ProtoRetentionClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_hub::append::TrustedEventScope;
use engram_hub::events::{SiteEventContext, SiteEventLedger};
use engram_hub::evidence::load_local_site_mcap_catalog;
use engram_hub::proposals::{
    ExpectedModelRun, ProposalAppendStatus, ProposalDomainPolicy, ProposalIngestContext,
    ProposalRequestContract, ProposalRunCandidate, ProposalRunDisposition, ProposalStore,
};
use engram_mcap_adapter::{index_file, IndexLimits};
use mcap::records::MessageHeader;
use prost::Message as _;
use prost_types::{value::Kind, Any, Struct, Timestamp, Value};
use serde_json::json;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

use mvp_source_policy::demo_source_policy;

type DemoResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

const DATABASE_ENV: &str = "ENGRAM_DEMO_DATABASE_URL";
const EVIDENCE_ROOT_ENV: &str = "ENGRAM_DEMO_EVIDENCE_ROOT";
const TENANT_ID: &str = "01920000-0000-7000-8000-000000000001";
const SITE_ID: &str = "01920000-0000-7000-8000-000000000101";
const PRIMARY_ACTOR_ID: &str = "01920000-0000-7000-8000-000000000201";
const MODEL_REGISTRY_ID: &str = "019c8f20-0000-7000-8000-000000000010";
const SOURCE_EVENT_ID: &str = "019c8f20-0000-7000-8000-000000000020";
const EVIDENCE_ID: &str = "019c8f20-0000-7000-8000-000000000030";
const MODEL_ACTOR_ID: &str = "019c8f20-0000-7000-8000-000000000040";
const MODEL_EVENT_ID: &str = "019c8f20-0000-7000-8000-000000000050";
const ROBOT_ID: &str = PRIMARY_ACTOR_ID;
const ROBOT_BOOT_ID: &str = "019c8f20-0000-7000-8000-000000000070";
const OBJECT_ID: &str = "019c8f20-0000-7000-8000-000000000001";
const SUBJECT_ID: &str = "019c8f20-0000-7000-8000-000000000002";
const PURPOSE: &str = "household";
const MCAP_ROOT_ID: &str = "mvp-vlm-fixture";
const MCAP_FILE_NAME: &str = "smolvlm-red-mug.mcap";
const HUB_MANIFEST_FILE_NAME: &str = "hub-catalog.json";
const INSPECTOR_MANIFEST_FILE_NAME: &str = "inspector-catalog.json";
const VLM_SOURCE_SIGNING_SEED: [u8; 32] = [0x3b; 32];
const RECORDED_BATCH: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/model/smolvlm-red-mug-proposal.json"
));
const DOMAIN_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/model-proposals/draft-m4-007-domain-policy.json"
));
const RECORDED_FRAME: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../demo/fixtures/vlm/red-mug-on-blue-table.png"
));

struct RecordedEvidence {
    content_sha256: [u8; 32],
    file_bytes: u64,
    hub_manifest_path: PathBuf,
}

#[tokio::main]
async fn main() -> ExitCode {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match run(&arguments).await {
        Ok(receipt) => {
            println!("{receipt}");
            ExitCode::SUCCESS
        }
        Err(code) => {
            eprintln!("{}", json!({"error": {"code": code}}));
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: &[String]) -> Result<serde_json::Value, &'static str> {
    if arguments
        != [
            "--database-url-env".to_owned(),
            DATABASE_ENV.to_owned(),
            "--evidence-root-env".to_owned(),
            EVIDENCE_ROOT_ENV.to_owned(),
            "--json".to_owned(),
        ]
    {
        return Err("INVALID_ARGUMENT");
    }
    let database_url = env::var(DATABASE_ENV).map_err(|_| "DATABASE_URL_UNAVAILABLE")?;
    let evidence_root = env::var(EVIDENCE_ROOT_ENV).map_err(|_| "EVIDENCE_ROOT_UNAVAILABLE")?;
    run_demo(&database_url, Path::new(&evidence_root))
        .await
        .map_err(|_| "VLM_PROPOSAL_DEMO_FAILED")
}

async fn run_demo(database_url: &str, evidence_root: &Path) -> DemoResult<serde_json::Value> {
    let evidence = create_recorded_evidence(evidence_root)?;
    append_source_event(database_url, &evidence).await?;
    seed_proposal_prerequisites(database_url).await?;
    index_recorded_evidence(database_url, evidence_root, &evidence).await?;
    bind_source_reference(database_url).await?;
    let evidence_message_count =
        verify_recorded_evidence(database_url, evidence_root, &evidence).await?;

    let domain_policy = proposal_policy()?;
    let context = proposal_context()?;
    let candidate = ProposalRunCandidate::decode(
        signed_model_run(&domain_policy)?,
        context.clone(),
        &domain_policy,
    )?;
    let registry = [model_proposal_run_schema_registration()];
    let mut store = ProposalStore::open_local_candidate(
        database_url,
        context,
        &registry,
        demo_source_policy()?,
        domain_policy,
    )
    .await?;
    let first = store.ingest(&candidate).await?;
    let retry = store.ingest(&candidate).await?;

    let claim = candidate.claims().first().ok_or("proposal Claim missing")?;
    let relation = candidate
        .evidence_relations()
        .first()
        .ok_or("proposal Evidence relation missing")?;
    if candidate.claims().len() != 1
        || candidate.evidence_relations().len() != 1
        || first.status() != ProposalAppendStatus::Accepted
        || retry.status() != ProposalAppendStatus::Duplicate
        || first.disposition() != ProposalRunDisposition::Proposed
        || claim.status().as_str() != "PROPOSED"
        || relation.evidence_reference().reference_ordinal() != 0
    {
        return Err("proposal receipt mismatch".into());
    }

    let client = connect(database_url).await?;
    let durable = client
        .query_one(
            "SELECT
                (SELECT count(*) FROM engram.events WHERE event_id = $1),
                (SELECT count(*) FROM engram.claims
                  WHERE source_event_id = $1 AND status = 'PROPOSED'),
                (SELECT count(*) FROM engram.claim_edges
                  WHERE source_event_id = $1
                    AND target_event_id = $2
                    AND target_evidence_reference_ordinal = 0
                    AND edge_kind = 'DERIVED_FROM'),
                (SELECT count(*) FROM engram.beliefs_current)",
            &[&uuid(MODEL_EVENT_ID), &uuid(SOURCE_EVENT_ID)],
        )
        .await?;
    let event_count = durable.get::<_, i64>(0);
    let claim_count = durable.get::<_, i64>(1);
    let edge_count = durable.get::<_, i64>(2);
    let belief_count = durable.get::<_, i64>(3);
    if (event_count, claim_count, edge_count, belief_count) != (1, 1, 1, 0) {
        return Err("durable proposal state mismatch".into());
    }

    Ok(json!({
        "belief_count": belief_count,
        "claim_id": Uuid::from_bytes(claim.claim_id().into_bytes()),
        "claim_status": claim.status().as_str(),
        "disposition": candidate.disposition().as_str(),
        "edge_id": Uuid::from_bytes(relation.edge_id().into_bytes()),
        "evidence_id": EVIDENCE_ID,
        "evidence_content_sha256": hex(&evidence.content_sha256),
        "evidence_file_bytes": evidence.file_bytes,
        "evidence_message_count": evidence_message_count,
        "evidence_ordinal": relation.evidence_reference().reference_ordinal(),
        "first_ingest": append_status(first.status()),
        "model_event_id": MODEL_EVENT_ID,
        "model_id": "smolvlm-local",
        "retry_ingest": append_status(retry.status()),
        "source_event_id": SOURCE_EVENT_ID,
    }))
}

async fn append_source_event(database_url: &str, evidence: &RecordedEvidence) -> DemoResult<()> {
    let wire = signed_source_event(evidence)?;
    let context = SiteEventContext::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRIMARY_ACTOR_ID),
        PURPOSE,
    )?;
    let registry = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        database_url,
        context,
        &registry,
        demo_source_policy()?,
    )
    .await?;
    ledger
        .append_local_candidate_batch(&[wire.as_slice()])
        .await?;

    Ok(())
}

async fn seed_proposal_prerequisites(database_url: &str) -> DemoResult<()> {
    let mut client = connect(database_url).await?;
    let transaction = client.transaction().await?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &MODEL_ACTOR_ID, &PURPOSE],
        )
        .await?;
    transaction
        .execute(
            "INSERT INTO engram.actors (
                actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope
             ) VALUES ($1, $2, $3, 'MODEL', 'Recorded SmolVLM', ARRAY[$4])",
            &[
                &uuid(MODEL_ACTOR_ID),
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &PURPOSE,
            ],
        )
        .await?;
    for (entity_id, name) in [(OBJECT_ID, "red ceramic mug"), (SUBJECT_ID, "blue table")] {
        transaction
            .execute(
                "INSERT INTO engram.entities (
                    entity_id, tenant_id, site_id, entity_type, canonical_name,
                    status, privacy_scope, purpose_scope
                 ) VALUES (
                    $1, $2, $3, 'OBJECT', $4, 'ACTIVE',
                    ARRAY['SENSITIVE_PERSONAL'], ARRAY[$5]
                 )",
                &[
                    &uuid(entity_id),
                    &uuid(TENANT_ID),
                    &uuid(SITE_ID),
                    &name,
                    &PURPOSE,
                ],
            )
            .await?;
    }
    transaction.commit().await?;
    Ok(())
}

async fn bind_source_reference(database_url: &str) -> DemoResult<()> {
    let mut client = connect(database_url).await?;
    let transaction = client.transaction().await?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[&TENANT_ID, &SITE_ID, &PRIMARY_ACTOR_ID, &PURPOSE],
        )
        .await?;
    transaction
        .execute(
            "INSERT INTO engram.event_mcap_evidence_references (
                tenant_id, site_id, event_id, reference_ordinal, evidence_id,
                selector_profile, channel_or_topic, time_mode,
                time_start_ns, time_end_exclusive_ns,
                frame_start, frame_end_exclusive, purpose_scope
             ) VALUES (
                $1, $2, $3, 0, $4,
                'mcap-log-time-channel-order-half-open-v0',
                '/camera/front/rgb', 'HALF_OPEN',
                1785853800000000000, 1785853801000000000, 0, 30,
                ARRAY[$5]
             )",
            &[
                &uuid(TENANT_ID),
                &uuid(SITE_ID),
                &uuid(SOURCE_EVENT_ID),
                &uuid(EVIDENCE_ID),
                &PURPOSE,
            ],
        )
        .await?;
    transaction.commit().await?;
    Ok(())
}

fn create_recorded_evidence(evidence_root: &Path) -> DemoResult<RecordedEvidence> {
    if !evidence_root.is_absolute() || !evidence_root.is_dir() {
        return Err("demo Evidence root is invalid".into());
    }
    let relative_path = Path::new(MCAP_FILE_NAME);
    let mut writer = mcap::Writer::new(File::create(evidence_root.join(relative_path))?)?;
    let channel_id = writer.add_channel(0, "/camera/front/rgb", "png", &BTreeMap::new())?;
    writer.write_to_known_channel(
        &MessageHeader {
            channel_id,
            sequence: 0,
            log_time: 1_785_853_800_000_000_000,
            publish_time: 1_785_853_800_000_000_000,
        },
        RECORDED_FRAME,
    )?;
    writer.finish()?;
    drop(writer);

    let limits = demo_evidence_limits();
    let raw = index_file(evidence_root, relative_path, None, &limits)?;
    if raw.channels.len() != 1
        || raw.messages.len() != 1
        || raw.messages[0].data_bytes != RECORDED_FRAME.len() as u64
        || raw.messages[0].channel_message_ordinal != 0
    {
        return Err("recorded MCAP fixture index mismatch".into());
    }
    let content_sha256 = *raw.byte_integrity_sha256.as_bytes();
    let content_hex = hex(&content_sha256);
    let common_entry = json!({
        "evidenceId": EVIDENCE_ID,
        "relativePath": MCAP_FILE_NAME,
        "contentSha256": content_hex,
        "privacyClass": "SENSITIVE_PERSONAL",
    });
    let hub_manifest_path = evidence_root.join(HUB_MANIFEST_FILE_NAME);
    fs::write(
        &hub_manifest_path,
        serde_json::to_vec(&json!({
            "profile": "engram.local-evidence-catalog/v0",
            "rootId": MCAP_ROOT_ID,
            "tenantId": TENANT_ID,
            "siteId": SITE_ID,
            "principalId": PRIMARY_ACTOR_ID,
            "purpose": PURPOSE,
            "entries": [common_entry.clone()],
        }))?,
    )?;
    fs::write(
        evidence_root.join(INSPECTOR_MANIFEST_FILE_NAME),
        serde_json::to_vec(&json!({
            "profile": "engram.local-evidence-catalog/v0",
            "root_id": MCAP_ROOT_ID,
            "tenant_id": TENANT_ID,
            "site_id": SITE_ID,
            "actor_id": PRIMARY_ACTOR_ID,
            "purpose": PURPOSE,
            "entries": [{
                "evidence_id": EVIDENCE_ID,
                "relative_path": MCAP_FILE_NAME,
                "content_sha256": content_hex,
                "privacy_class": "SENSITIVE_PERSONAL",
            }],
        }))?,
    )?;
    Ok(RecordedEvidence {
        content_sha256,
        file_bytes: raw.file_bytes,
        hub_manifest_path,
    })
}

async fn index_recorded_evidence(
    database_url: &str,
    evidence_root: &Path,
    evidence: &RecordedEvidence,
) -> DemoResult<()> {
    let scope = TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRIMARY_ACTOR_ID),
        uuid(ROBOT_ID),
        PURPOSE,
    )?;
    load_local_site_mcap_catalog(
        database_url,
        &scope,
        &evidence.hub_manifest_path,
        evidence_root,
        demo_evidence_limits(),
    )
    .await?;
    Ok(())
}

async fn verify_recorded_evidence(
    database_url: &str,
    evidence_root: &Path,
    evidence: &RecordedEvidence,
) -> DemoResult<usize> {
    let scope = TrustedEventScope::new(
        uuid(TENANT_ID),
        uuid(SITE_ID),
        uuid(PRIMARY_ACTOR_ID),
        uuid(ROBOT_ID),
        PURPOSE,
    )?;
    let catalog = load_local_site_mcap_catalog(
        database_url,
        &scope,
        &evidence.hub_manifest_path,
        evidence_root,
        demo_evidence_limits(),
    )
    .await?;
    let resolved = catalog
        .open_event_reference(uuid(SOURCE_EVENT_ID), 0)
        .await?;
    if resolved.messages().len() != 1 {
        return Err("recorded Evidence selection mismatch".into());
    }
    Ok(resolved.messages().len())
}

fn demo_evidence_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}

fn proposal_context() -> DemoResult<ProposalIngestContext> {
    Ok(ProposalIngestContext::new(
        scope_id(TENANT_ID),
        site_id(SITE_ID),
        actor_id(MODEL_ACTOR_ID),
        ScopeValue::new(PURPOSE).expect("hard-coded demo purpose"),
        PrivacyClass::SensitivePersonal,
        WorldValidInterval::new(ExactTimestamp::new(1_785_853_800, 123_456_789)?, None)?,
        ProposalRequestContract::new(
            event_id(SOURCE_EVENT_ID),
            0,
            digest("5bf166ae90f19b88c42c995280d2c290d3452eef854d4e3e6929196a218edcf5")?,
            vec![entity_id(SUBJECT_ID), entity_id(OBJECT_ID)],
            vec![Predicate::new("supports")?],
            ExpectedModelRun::new(
                model_id(MODEL_REGISTRY_ID),
                "smolvlm-local".to_owned(),
                ProposerVersion::new("72e986006ef53e37cdd3f6d4241c90b0f01df376+llama.cpp-b10567")?,
                digest("9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4")?,
                digest("d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150")?,
                digest("bae0f351abe07886e863f27200dd5a97fd33b444c17ef228662579462db52adb")?,
                digest("7f6cba5c162894fbc015ee0095fdb1833ad66d4f2f87df865ede0d1d15076a59")?,
            )?,
        )?,
    ))
}

fn proposal_policy() -> DemoResult<ProposalDomainPolicy> {
    Ok(ProposalDomainPolicy::compile(
        DOMAIN_POLICY.to_vec().into_boxed_slice(),
    )?)
}

fn signed_source_event(evidence: &RecordedEvidence) -> DemoResult<Vec<u8>> {
    let object = EvidenceObject {
        evidence_id: uuid(EVIDENCE_ID).into_bytes().to_vec(),
        site_id: uuid(SITE_ID).into_bytes().to_vec(),
        kind: EvidenceKind::Mcap as i32,
        uri: "mcap://fixture/smolvlm-red-mug".to_owned(),
        mime_type: "application/mcap".to_owned(),
        byte_size: evidence.file_bytes,
        sha256: evidence.content_sha256.to_vec(),
        created_at: Some(Timestamp {
            seconds: 1_785_853_800,
            nanos: 0,
        }),
        encrypted: false,
        key_reference: vec![],
        retention_class: ProtoRetentionClass::AuditRequired as i32,
        privacy_class: ProtoPrivacyClass::SensitivePersonal as i32,
        source_actor_id: uuid(PRIMARY_ACTOR_ID).into_bytes().to_vec(),
        metadata: Some(Struct::default()),
    };
    let envelope = EventEnvelope {
        event_id: uuid(SOURCE_EVENT_ID).into_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
        site_id: uuid(SITE_ID).into_bytes().to_vec(),
        source_actor_id: uuid(PRIMARY_ACTOR_ID).into_bytes().to_vec(),
        robot_id: uuid(ROBOT_ID).into_bytes().to_vec(),
        robot_boot_id: uuid(ROBOT_BOOT_ID).into_bytes().to_vec(),
        source_sequence: Some(1),
        observed_at: Some(Timestamp {
            seconds: 1_785_853_800,
            nanos: 0,
        }),
        recorded_at: Some(Timestamp {
            seconds: 1_785_853_801,
            nanos: 0,
        }),
        clock_uncertainty_ms: 0,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: 1_785_853_800_000,
            logical_counter: 0,
            node_id: b"recorded-camera".to_vec(),
            source_clock_uncertainty_ms: 0,
        }),
        event_type: EVIDENCE_OBJECT_EVENT_TYPE.to_owned(),
        schema_version: EVIDENCE_OBJECT_SCHEMA_VERSION.to_owned(),
        payload: Some(Any {
            type_url: EVIDENCE_OBJECT_TYPE_URL.to_owned(),
            value: object.encode_to_vec(),
        }),
        causal_parent_ids: vec![],
        evidence_refs: vec![EvidenceReference {
            evidence_id: uuid(EVIDENCE_ID).into_bytes().to_vec(),
            start_time: Some(Timestamp {
                seconds: 1_785_853_800,
                nanos: 0,
            }),
            end_time: Some(Timestamp {
                seconds: 1_785_853_801,
                nanos: 0,
            }),
            frame_start: Some(0),
            frame_end: Some(30),
            channel_or_topic: "/camera/front/rgb".to_owned(),
            ..EvidenceReference::default()
        }],
        trace_id: vec![0x33; 16],
        content_hash: vec![],
        signature: None,
        privacy_class: ProtoPrivacyClass::SensitivePersonal as i32,
        retention_class: ProtoRetentionClass::AuditRequired as i32,
    };
    let registry = [evidence_object_schema_registration()];
    let unsigned = decode_and_validate(&envelope.encode_to_vec(), &registry)?;
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)?;
    Ok(sign(
        &unsigned,
        &SigningKeyRecord::new(&SigningKey::from_bytes(&VLM_SOURCE_SIGNING_SEED), validity),
    )?
    .wire()
    .to_vec())
}

fn signed_model_run(policy: &ProposalDomainPolicy) -> DemoResult<Vec<u8>> {
    let payload = Struct {
        fields: BTreeMap::from([
            string_value("contract_version", "engram.model-proposal-run/v1"),
            string_value("proposal_batch_json", std::str::from_utf8(RECORDED_BATCH)?),
            string_value("calibration_domain", "visual-relation-demo"),
            string_value("domain_policy_epoch", &policy.policy_epoch().to_string()),
            string_value("domain_policy_sha256", &hex(policy.sha256())),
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
            string_value("disposition", "PROPOSED"),
        ]),
    };
    let envelope = EventEnvelope {
        event_id: uuid(MODEL_EVENT_ID).into_bytes().to_vec(),
        tenant_id: uuid(TENANT_ID).into_bytes().to_vec(),
        site_id: uuid(SITE_ID).into_bytes().to_vec(),
        source_actor_id: uuid(MODEL_ACTOR_ID).into_bytes().to_vec(),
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
        causal_parent_ids: vec![uuid(SOURCE_EVENT_ID).into_bytes().to_vec()],
        evidence_refs: vec![],
        trace_id: vec![0x44; 16],
        content_hash: vec![],
        signature: None,
        privacy_class: ProtoPrivacyClass::SensitivePersonal as i32,
        retention_class: ProtoRetentionClass::AuditRequired as i32,
    };
    let registry = [model_proposal_run_schema_registration()];
    let unsigned = SchemaAdmission::new(&registry)?.decode(&envelope.encode_to_vec())?;
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0)?;
    Ok(sign(
        &unsigned,
        &SigningKeyRecord::new(&SigningKey::from_bytes(&[0x2a; 32]), validity),
    )?
    .wire()
    .to_vec())
}

async fn connect(database_url: &str) -> DemoResult<Client> {
    let (client, connection) = tokio_postgres::connect(database_url, NoTls).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    Ok(client)
}

const fn append_status(status: ProposalAppendStatus) -> &'static str {
    match status {
        ProposalAppendStatus::Accepted => "ACCEPTED",
        ProposalAppendStatus::Duplicate => "DUPLICATE",
    }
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
    Uuid::parse_str(value).expect("hard-coded demo UUID")
}

fn scope_id(value: &str) -> ScopeId {
    ScopeId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Scope UUIDv7")
}

fn site_id(value: &str) -> SiteId {
    SiteId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Site UUIDv7")
}

fn actor_id(value: &str) -> ActorId {
    ActorId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Actor UUIDv7")
}

fn event_id(value: &str) -> EventId {
    EventId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Event UUIDv7")
}

fn entity_id(value: &str) -> EntityId {
    EntityId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Entity UUIDv7")
}

fn model_id(value: &str) -> ModelId {
    ModelId::from_bytes(uuid(value).into_bytes()).expect("hard-coded demo Model UUIDv7")
}

fn digest(value: &str) -> DemoResult<Sha256Digest> {
    let mut bytes = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] = u8::from_str_radix(std::str::from_utf8(chunk)?, 16)?;
    }
    Ok(Sha256Digest::from_bytes(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn command_rejects_every_surface_except_the_fixed_demo_invocation() {
        assert_eq!(run(&[]).await, Err("INVALID_ARGUMENT"));
        assert_eq!(
            run(&[
                "--database-url-env".to_owned(),
                "OTHER_DATABASE_URL".to_owned(),
                "--json".to_owned(),
            ])
            .await,
            Err("INVALID_ARGUMENT")
        );
    }

    #[test]
    fn recorded_fixture_decodes_to_one_proposed_claim_and_exact_evidence() {
        let policy = proposal_policy().expect("domain policy");
        let candidate = ProposalRunCandidate::decode(
            signed_model_run(&policy).expect("signed model run"),
            proposal_context().expect("proposal context"),
            &policy,
        )
        .expect("recorded proposal candidate");

        assert_eq!(candidate.disposition(), ProposalRunDisposition::Proposed);
        assert_eq!(candidate.claims().len(), 1);
        assert_eq!(candidate.claims()[0].status().as_str(), "PROPOSED");
        assert_eq!(candidate.evidence_relations().len(), 1);
        assert_eq!(
            candidate.evidence_relations()[0]
                .evidence_reference()
                .reference_ordinal(),
            0
        );
    }

    #[test]
    fn recorded_source_event_matches_the_robot_bound_demo_policy() {
        let evidence = RecordedEvidence {
            content_sha256: [0x11; 32],
            file_bytes: 1,
            hub_manifest_path: PathBuf::from("unused-in-signing"),
        };
        let registry = [evidence_object_schema_registration()];
        let validated = decode_and_validate(
            &signed_source_event(&evidence).expect("signed source Event"),
            &registry,
        )
        .expect("schema-valid source Event");
        demo_source_policy()
            .expect("demo source policy")
            .evaluate(validated)
            .expect("robot-bound source admission");
    }
}
