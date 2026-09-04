//! Durable identity-input reconciliation, not a real capture/review fixture.

use std::fmt::Write as _;

use ed25519_dalek::SigningKey;
use engram_core::entity::{
    ActorId, EntityId, EventId, EvidenceSegmentId, HypothesisId, IdentityCandidate,
    IdentityCandidateProbability, IdentityHypothesis, IdentityHypothesisStatus, MergePolicy,
    ProbabilityTolerance, ResolutionId,
};
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::entities::{EntityRegistry, EntityRegistryContext, EntityRegistryError};
use engram_hub::events::{SiteEventContext, SiteEventLedger};
use engram_hub::identity::{HumanIdentityOutcome, IdentityResolutionCommand, IdentityWorkflow};
use prost::Message as _;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn identity_hypothesis_exact_retry_survives_reconnect_and_projection_change() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(check_retry());
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}

async fn registry(url: &str, threshold: f64) -> EntityRegistry {
    EntityRegistry::open_local_candidate(
        url,
        EntityRegistryContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        MergePolicy::new(threshold, ProbabilityTolerance::new(0.000_001).unwrap()).unwrap(),
    )
    .await
    .unwrap()
}

async fn fixture_admin(url: &str) -> Client {
    let admin = connect(url).await;
    admin
        .query_one(
            "SELECT set_config('engram.tenant_id', $1, false),
        set_config('engram.site_id', $2, false), set_config('engram.actor_id', $3, false),
        set_config('engram.purpose', 'fixture', false)",
            &[&id(2).to_string(), &id(3).to_string(), &id(4).to_string()],
        )
        .await
        .unwrap();
    admin
}

async fn check_retry() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed(&url, &admin_url).await;
    let input = hypothesis(0.6, false);
    let mut writer = registry(&url, 0.99).await;
    writer.record_hypothesis(&input).await.unwrap();
    drop(writer);
    let mut writer = registry(&url, 0.99).await;
    // Lost acknowledgement followed by a new connection must return success.
    writer.record_hypothesis(&input).await.unwrap();
    writer
        .record_hypothesis(&hypothesis(0.6, true))
        .await
        .unwrap();
    assert_eq!(
        writer.record_hypothesis(&hypothesis(0.7, false)).await,
        Err(EntityRegistryError::Conflict)
    );
    let mut changed_policy = registry(&url, 0.98).await;
    assert_eq!(
        changed_policy.record_hypothesis(&input).await,
        Err(EntityRegistryError::Conflict)
    );
    let second = hypothesis_with_id(32, 0.6, false);
    let admin = fixture_admin(&admin_url).await;
    check_concurrent_insert(&url, &admin, second).await;
    let mut concurrent = registry(&url, 0.99).await;
    // Exercise the existing canonical workflow; this synthetic admitted Event
    // is not the typed source-review evidence required by E-05 real import.
    let mut review = IdentityWorkflow::open_local_candidate(
        &url,
        EntityRegistryContext::new(id(2), id(3), id(17), "fixture").unwrap(),
    )
    .await
    .unwrap();
    review
        .resolve(
            IdentityResolutionCommand::new(
                ResolutionId::from_bytes(id(40).into_bytes()).unwrap(),
                input.hypothesis_id(),
                EventId::from_bytes(id(31).into_bytes()).unwrap(),
                HumanIdentityOutcome::ConfirmNewEntity,
                "synthetic retry fixture",
            )
            .unwrap(),
        )
        .await
        .unwrap();
    writer.record_hypothesis(&input).await.unwrap();
    let (left, right) = tokio::join!(
        writer.record_hypothesis(&input),
        concurrent.record_hypothesis(&input)
    );
    assert!(left.is_ok() && right.is_ok());
    check_hidden_parents(&admin, &mut writer, &input).await;
    let row = admin
        .query_one(
            "SELECT (SELECT count(*) FROM engram.identity_hypotheses),
        (SELECT count(*) FROM engram.identity_hypothesis_candidates),
        (SELECT count(*) FROM engram.identity_hypothesis_evidence_segments)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (2, 4, 2)
    );
}

async fn check_concurrent_insert(url: &str, admin: &Client, input: IdentityHypothesis) {
    let url = format!("{url}?options=-c%20default_transaction_isolation%3Dserializable");
    let mut first = registry(&url, 0.99).await;
    let mut second = registry(&url, 0.99).await;
    let lock_id = Uuid::from_bytes(input.hypothesis_id().into_bytes());
    admin
        .query_one(
            "SELECT pg_advisory_lock(hashtextextended($1::uuid::text, 0))",
            &[&lock_id],
        )
        .await
        .unwrap();
    let repeated = input.clone();
    let left = tokio::spawn(async move { first.record_hypothesis(&input).await });
    let right = tokio::spawn(async move { second.record_hypothesis(&repeated).await });
    // Both transactions must establish their initial snapshot before either
    // can insert; do not rely on incidental scheduling for this regression.
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let row = admin
                .query_one(
                    "SELECT count(*) FROM pg_locks AS locks
                JOIN pg_stat_activity AS activity ON activity.pid = locks.pid
                WHERE activity.datname = current_database() AND locks.locktype = 'advisory'
                AND NOT locks.granted",
                    &[],
                )
                .await
                .unwrap();
            if row.get::<_, i64>(0) == 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    admin
        .query_one(
            "SELECT pg_advisory_unlock(hashtextextended($1::uuid::text, 0))",
            &[&lock_id],
        )
        .await
        .unwrap();
    assert_eq!(left.await.unwrap(), Ok(()));
    assert_eq!(right.await.unwrap(), Ok(()));
}

async fn check_hidden_parents(
    admin: &Client,
    writer: &mut EntityRegistry,
    input: &IdentityHypothesis,
) {
    for table in ["entities", "events", "actors", "evidence_segments"] {
        admin
            .batch_execute(&format!(
                "CREATE POLICY identity_test_hidden_parent ON engram.{table}
            AS RESTRICTIVE FOR SELECT TO engram_app USING (false)"
            ))
            .await
            .unwrap();
        let result = writer.record_hypothesis(input).await;
        admin
            .batch_execute(&format!(
                "DROP POLICY identity_test_hidden_parent ON engram.{table}"
            ))
            .await
            .unwrap();
        assert_eq!(result, Err(EntityRegistryError::NotFound), "hidden {table}");
    }
    writer.record_hypothesis(input).await.unwrap();
}

fn hypothesis(known_probability: f64, reverse: bool) -> IdentityHypothesis {
    hypothesis_with_id(30, known_probability, reverse)
}

fn hypothesis_with_id(suffix: u8, known_probability: f64, reverse: bool) -> IdentityHypothesis {
    let mut candidates = vec![
        IdentityCandidateProbability::new(
            IdentityCandidate::Known(EntityId::from_bytes(id(16).into_bytes()).unwrap()),
            known_probability,
        )
        .unwrap(),
        IdentityCandidateProbability::new(IdentityCandidate::NewEntity, 1.0 - known_probability)
            .unwrap(),
    ];
    if reverse {
        candidates.reverse();
    }
    IdentityHypothesis::new(
        HypothesisId::from_bytes(id(suffix).into_bytes()).unwrap(),
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        EntityId::from_bytes(id(15).into_bytes()).unwrap(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        IdentityHypothesisStatus::Unresolved,
        candidates,
        vec![EvidenceSegmentId::from_bytes(id(20).into_bytes()).unwrap()],
        ProbabilityTolerance::new(0.000_001).unwrap(),
    )
    .unwrap()
}

async fn seed(url: &str, admin_url: &str) {
    let admin = fixture_admin(admin_url).await;
    admin.execute("INSERT INTO engram.actors (actor_id, tenant_id, site_id, actor_type, display_name, purpose_scope)
        VALUES ($1,$2,$3,'HUMAN','Synthetic reviewer',ARRAY['fixture'])", &[&id(17), &id(2), &id(3)]).await.unwrap();
    let schemas = [evidence_object_schema_registration()];
    let mut events = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        &schemas,
        test_policy(),
    )
    .await
    .unwrap();
    events
        .append_local_candidate_batch(&[include_bytes!("../../../tests/fixtures/golden_event.pb")])
        .await
        .unwrap();
    let review = signed_review_fixture();
    let mut review_events = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(17), "fixture").unwrap(),
        &schemas,
        test_policy(),
    )
    .await
    .unwrap();
    let appended = review_events
        .append_local_candidate_batch(&[&review])
        .await
        .unwrap();
    assert!(matches!(
        appended.results[0].disposition,
        engram_hub::events::EventAppendDisposition::Accepted { .. }
    ));
    for (entity, status) in [(15, "UNRESOLVED"), (16, "ACTIVE")] {
        admin.execute("INSERT INTO engram.entities (entity_id, tenant_id, site_id, entity_type, status, privacy_scope, purpose_scope)
            VALUES ($1, $2, $3, 'OBJECT', $4::text::engram.entity_status, ARRAY['SENSITIVE_PERSONAL'], ARRAY['fixture'])",
            &[&id(entity), &id(2), &id(3), &status]).await.unwrap();
    }
    admin.execute("INSERT INTO engram.evidence_objects (evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size, sha256,
        created_at, retention_class, privacy_class, source_actor_id, purpose_scope)
        VALUES ($1,$2,$3,'MCAP','mcap://fixture/audio','application/mcap',0,decode(repeat('11',32),'hex'),
        now(),'TASK_WINDOW','SENSITIVE_PERSONAL',$4,ARRAY['fixture'])", &[&id(10), &id(2), &id(3), &id(4)]).await.unwrap();
    admin.execute("INSERT INTO engram.evidence_segments (evidence_segment_id, tenant_id, site_id, evidence_id, purpose_scope)
        VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&id(20), &id(2), &id(3), &id(10)]).await.unwrap();
}

fn signed_review_fixture() -> Vec<u8> {
    // Synthetic key distinct from the golden adapter key, never a credential.
    let key = SigningKey::from_bytes(&[0x42; 32]);
    let mut event =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    event.event_id = id(31).into_bytes().to_vec();
    event.source_actor_id = id(17).into_bytes().to_vec();
    let payload = event.payload.as_mut().unwrap();
    let mut evidence = EvidenceObject::decode(payload.value.as_slice()).unwrap();
    evidence.evidence_id = id(18).into_bytes().to_vec();
    evidence.source_actor_id = id(17).into_bytes().to_vec();
    payload.value = evidence.encode_to_vec();
    event.source_sequence = event.source_sequence.map(|value| value + 1);
    event.content_hash.clear();
    event.signature = None;
    let schemas = [evidence_object_schema_registration()];
    let unsigned = decode_and_validate(&event.encode_to_vec(), &schemas).unwrap();
    sign(
        &unsigned,
        &SigningKeyRecord::new(
            &key,
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

fn test_policy() -> SourceAdmissionPolicySnapshot {
    let mut value: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let mut reviewer = value["sources"][0].clone();
    reviewer["source_actor_id"] = serde_json::json!(id(17).simple().to_string());
    let mut public_key = String::new();
    for byte in SigningKey::from_bytes(&[0x42; 32])
        .verifying_key()
        .as_bytes()
    {
        write!(public_key, "{byte:02x}").unwrap();
    }
    reviewer["keys"][0]["public_key"] = serde_json::json!(public_key);
    value["sources"].as_array_mut().unwrap().push(reviewer);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&value).unwrap().into_boxed_slice())
        .unwrap()
}

fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}
