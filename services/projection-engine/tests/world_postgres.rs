//! Real `PostgreSQL` structural projection/rebuild evidence, not captured observations.

use ed25519_dalek::SigningKey;
use engram_core::{
    claim::{
        ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
        ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
        ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
    },
    claim_edge::{
        EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
        NewClaimEvidenceRelation,
    },
    entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId},
    event::evidence_object_schema_registration,
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_hub::{
    claims::{ClaimStore, ClaimStoreContext},
    events::{SiteEventContext, SiteEventLedger},
};
use engram_projection_engine::{
    rebuild_beliefs, PostgresProjectionRepository, ProjectKeyRequest, ProjectKeyStatus,
    ProjectionRepository, RebuildDisposition, RebuildPoint, RebuildRequest,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const GOLDEN_WIRE: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");
const GOLDEN_POLICY: &[u8] =
    include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json");

#[test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
fn world_profiles_persist_reopen_and_rebuild_without_duplicate_revisions() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(check_world_profiles());
}

async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}

async fn check_world_profiles() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed(&url, &admin_url).await;
    let mut claims = ClaimStore::open_local_candidate(&url, context())
        .await
        .unwrap();
    let mut repository = PostgresProjectionRepository::new(connect(&url).await);
    let profiles = [
        StarterProfile::OwnedByV1,
        StarterProfile::NormalLocationV1,
        StarterProfile::ObservedAtV1,
        StarterProfile::InsideV1,
        StarterProfile::OnV1,
        StarterProfile::InRoomV1,
        StarterProfile::TraversableV1,
    ];
    for (index, profile) in profiles.into_iter().enumerate() {
        let number = u8::try_from(index).unwrap();
        let claim_id = append_world_claim(&mut claims, number, profile).await;
        let request = ProjectKeyRequest::new(
            context(),
            StarterProjectionTarget::new(
                entity(15),
                Predicate::new(profile.predicate()).unwrap(),
                scope(),
                profile,
                time(5),
            ),
            validations(claim_id),
        )
        .unwrap();
        let first = repository.project_key(request.clone()).await.unwrap();
        assert_eq!(first.status(), ProjectKeyStatus::Changed);
        let retry = repository.project_key(request).await.unwrap();
        assert_eq!(retry.status(), ProjectKeyStatus::Unchanged);
        assert_eq!(first.belief_history_id(), retry.belief_history_id());
        assert_eq!(
            first.projection_output_sha256(),
            retry.projection_output_sha256()
        );
    }
    drop(repository);
    drop(claims);
    let mut reopened = connect(&url).await;
    let result = rebuild_beliefs(
        &mut reopened,
        &RebuildRequest::new(context(), RebuildPoint::Current),
        &SigningKey::from_bytes(&[19; 32]),
    )
    .await
    .unwrap();
    assert_eq!(result.disposition(), RebuildDisposition::VerifiedCurrent);
    let mut admin = connect(&admin_url).await;
    check_database_profile_constraints(&mut admin).await;
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.beliefs_current),
        (SELECT count(*) FROM engram.belief_history), (SELECT count(*) FROM engram.belief_projection_outbox)", &[]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (7, 7, 7)
    );
    let row = admin
        .query_one(
            "SELECT selected_value FROM engram.beliefs_current WHERE predicate = 'traversable'",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        row.get::<_, serde_json::Value>(0),
        serde_json::json!({"boolean": false})
    );
}

async fn check_database_profile_constraints(admin: &mut Client) {
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute(
        "CREATE TEMP TABLE world_profile_constraint_probe
        (LIKE engram.beliefs_current INCLUDING CONSTRAINTS);
        INSERT INTO world_profile_constraint_probe SELECT * FROM engram.beliefs_current;",
    )
    .await
    .unwrap();
    for invalid in [
        "projection_profile = NULL",
        "projection_profile = 'UNSUPPORTED_V1'",
        "predicate = 'normal_location', projection_profile = 'OBSERVED_AT_V1'",
    ] {
        tx.batch_execute("SAVEPOINT invalid_profile").await.unwrap();
        let error = tx
            .batch_execute(&format!(
                "UPDATE world_profile_constraint_probe SET {invalid}"
            ))
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
        );
        tx.batch_execute("ROLLBACK TO SAVEPOINT invalid_profile")
            .await
            .unwrap();
    }
    tx.rollback().await.unwrap();
}

async fn append_world_claim(
    claims: &mut ClaimStore,
    number: u8,
    profile: StarterProfile,
) -> ClaimId {
    let claim_id = ClaimId::from_bytes(id(50 + number).into_bytes()).unwrap();
    let value = if profile == StarterProfile::TraversableV1 {
        ScalarValue::Boolean(false)
    } else {
        ScalarValue::Entity(entity(16))
    };
    let provenance = ClaimProvenance::new(
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        Proposer::Service(ProposerVersion::new("world-fixture/v1").unwrap()),
    );
    let candidate = NewClaim::new(
        claim_id,
        ClaimProposition::new(
            entity(15),
            Predicate::new(profile.predicate()).unwrap(),
            value,
            None,
        ),
        WorldValidInterval::new(time(0), Some(time(10))).unwrap(),
        provenance.clone(),
        scope(),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(0.8).unwrap(),
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .unwrap();
    claims.append_claim(&candidate).await.unwrap();
    let edge = NewClaimEvidenceRelation::new(
        EdgeId::from_bytes(id(70 + number).into_bytes()).unwrap(),
        claim_id,
        EventEvidenceReferenceKey::new(EventId::from_bytes(id(1).into_bytes()).unwrap(), 1)
            .unwrap(),
        EvidenceRelationKind::DerivedFrom,
        EdgeProvenance::new(provenance, None),
        EdgeScope::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            SiteId::from_bytes(id(3).into_bytes()).unwrap(),
            token(),
        ),
        StructuredValue::empty(),
    );
    claims.append_claim_evidence_relation(&edge).await.unwrap();
    claim_id
}

fn validations(claim_id: ClaimId) -> Vec<BoundValidatorResult> {
    [
        (ValidatorKind::Schema, ReasonCode::ClaimSchemaValid),
        (ValidatorKind::Signature, ReasonCode::SourceSignatureValid),
        (
            ValidatorKind::SourceRegistration,
            ReasonCode::SourcePolicyMatchedLocalCandidate,
        ),
        (ValidatorKind::Expiry, ReasonCode::ClaimCurrent),
    ]
    .into_iter()
    .map(|(kind, reason)| {
        BoundValidatorResult::new(
            ValidationTarget::claim(claim_id),
            time(5),
            ValidatorResult::new(kind, ValidatorVerdict::Support, [reason]).unwrap(),
        )
    })
    .collect()
}

async fn seed(url: &str, admin_url: &str) {
    let registry = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        &registry,
        SourceAdmissionPolicySnapshot::compile(GOLDEN_POLICY.into()).unwrap(),
    )
    .await
    .unwrap();
    let appended = ledger
        .append_local_candidate_batch(&[GOLDEN_WIRE])
        .await
        .unwrap();
    assert_eq!(appended.results.len(), 1);
    let mut admin = connect(admin_url).await;
    let tx = admin.transaction().await.unwrap();
    tx.query_one(
        "SELECT set_config('engram.tenant_id', $1, true), set_config('engram.site_id', $2, true),
        set_config('engram.actor_id', $3, true), set_config('engram.purpose', 'fixture', true)",
        &[&id(2).to_string(), &id(3).to_string(), &id(4).to_string()],
    )
    .await
    .unwrap();
    for entity_id in [id(15), id(16)] {
        tx.execute("INSERT INTO engram.entities (entity_id,tenant_id,site_id,entity_type,canonical_name,status,privacy_scope,purpose_scope)
            VALUES ($1,$2,$3,'OBJECT','World fixture','ACTIVE',ARRAY['SENSITIVE_PERSONAL'],ARRAY['fixture'])",
            &[&entity_id, &id(2), &id(3)]).await.unwrap();
    }
    // Synthetic catalog membership only: no sensor bytes or geometry qualification is claimed.
    tx.execute("INSERT INTO engram.evidence_objects (evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,
        created_at,retention_class,privacy_class,source_actor_id,purpose_scope)
        VALUES ($1,$2,$3,'MCAP','mcap://fixture/audio','application/mcap',0,decode(repeat('11',32),'hex'),
        to_timestamp(1785853800),'TASK_WINDOW','SENSITIVE_PERSONAL',$4,ARRAY['fixture'])", &[&id(10), &id(2), &id(3), &id(4)]).await.unwrap();
    tx.execute("INSERT INTO engram.mcap_catalogs (tenant_id,site_id,evidence_id,evidence_kind,file_bytes,content_sha256,catalog_sha256,
        locator_kind,local_root_id,relative_path,selector_profile,schema_count,channel_count,message_count,metadata_count,purpose_scope)
        VALUES ($1,$2,$3,'MCAP',0,decode(repeat('11',32),'hex'),decode(repeat('22',32),'hex'),'LOCAL','fixture','audio.mcap',
        'mcap-log-time-channel-order-half-open-v0',0,0,0,0,ARRAY['fixture'])", &[&id(2), &id(3), &id(10)]).await.unwrap();
    tx.execute("INSERT INTO engram.event_mcap_evidence_references (tenant_id,site_id,event_id,reference_ordinal,evidence_id,
        selector_profile,channel_or_topic,time_mode,purpose_scope) VALUES ($1,$2,$3,1,$4,
        'mcap-log-time-channel-order-half-open-v0','/microphone/front/audio','ALL',ARRAY['fixture'])",
        &[&id(2), &id(3), &id(1), &id(10)]).await.unwrap();
    tx.commit().await.unwrap();
}

fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}
fn entity(suffix: u8) -> EntityId {
    EntityId::from_bytes(id(suffix).into_bytes()).unwrap()
}
fn token() -> ScopeValue {
    ScopeValue::new("fixture").unwrap()
}
fn time(offset: i64) -> ExactTimestamp {
    ExactTimestamp::new(1_785_853_800 + offset, 0).unwrap()
}
fn context() -> ClaimStoreContext {
    ClaimStoreContext::new(id(2), id(3), id(4), "fixture").unwrap()
}
fn scope() -> ClaimScope {
    ClaimScope::new(
        SiteId::from_bytes(id(3).into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        token(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}
