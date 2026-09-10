//! Real canonical legacy memory through Inspector and the current `MemoryRead` owner.
//! Golden source/catalog and validator facts are structural fixtures, not native qualification.
use super::*;
use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimStatus, EmbodimentConstraints, NewClaim, Predicate,
    Proposer, ProposerVersion, ScalarValue, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
    NewClaimEvidenceRelation,
};
use engram_core::entity::{ActorId, ClaimId, EventId, Probability};
use engram_core::event::evidence_object_schema_registration;
use engram_hub::claims::{ClaimStore, ClaimStoreContext};
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_projection_engine::{
    PostgresProjectionRepository, ProjectKeyRequest, ProjectKeyStatus, ProjectionRepository,
};
use engram_state::starter::{BoundValidatorResult, StarterProjectionTarget, ValidationTarget};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use tokio_postgres::Client;

fn time(offset: i64) -> ExactTimestamp {
    ExactTimestamp::new(1_785_853_800 + offset, 0).unwrap()
}
fn entity(value: u64) -> EntityId {
    EntityId::from_bytes(id(value).into_bytes()).unwrap()
}
fn claim_context() -> ClaimStoreContext {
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
        ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}
async fn connect(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    client
}
fn request(mode: InspectorWorldMode, world_at: ExactTimestamp) -> InspectorWorldRequest {
    InspectorWorldRequest::new(
        vec![InspectorWorldKey::new(
            entity(15),
            StarterProfile::TraversableV1,
        )],
        world_at,
        mode,
        32,
        1_048_576,
        vec![],
    )
    .unwrap()
}
fn legacy_registrations() -> &'static [engram_core::event::EventSchemaRegistration<'static>] {
    static REGISTRATIONS: std::sync::OnceLock<
        [engram_core::event::EventSchemaRegistration<'static>; 1],
    > = std::sync::OnceLock::new();
    REGISTRATIONS.get_or_init(|| [evidence_object_schema_registration()])
}

async fn seed(url: &str, admin_url: &str) {
    let registrations = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        url,
        SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
        &registrations,
        policy(),
    )
    .await
    .unwrap();
    let appended = ledger
        .append_local_candidate_batch(&[include_bytes!(
            "../../../../../tests/fixtures/golden_event.pb"
        )])
        .await
        .unwrap();
    assert!(matches!(
        appended.results[0].disposition,
        EventAppendDisposition::Accepted(_)
    ));
    let mut admin = connect(admin_url).await;
    let tx = admin.transaction().await.unwrap();
    tx.query_one(
        "SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose','fixture',true)",
        &[&id(2).to_string(), &id(3).to_string(), &id(4).to_string()],
    ).await.unwrap();
    tx.execute("INSERT INTO engram.entities (entity_id,tenant_id,site_id,entity_type,canonical_name,status,privacy_scope,purpose_scope) VALUES ($1,$2,$3,'OBJECT','Rohan’s arbitrary corridor 42','ACTIVE',ARRAY['SENSITIVE_PERSONAL'],ARRAY['fixture'])", &[&id(15), &id(2), &id(3)]).await.unwrap();
    // Synthetic catalog membership only: no sensor bytes or geometry qualification is claimed.
    tx.execute("INSERT INTO engram.evidence_objects (evidence_id,tenant_id,site_id,kind,uri,mime_type,byte_size,sha256,
        created_at,retention_class,privacy_class,source_actor_id,purpose_scope)
        VALUES ($1,$2,$3,'MCAP','mcap://fixture/audio','application/mcap',0,decode(repeat('11',32),'hex'),
        to_timestamp(1785853800),'TASK_WINDOW','SENSITIVE_PERSONAL',$4,ARRAY['fixture'])", &[&id(10), &id(2), &id(3), &id(4)]).await.unwrap();
    tx.execute("INSERT INTO engram.evidence_segments (evidence_segment_id,tenant_id,site_id,evidence_id,purpose_scope)
        VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&id(20), &id(2), &id(3), &id(10)]).await.unwrap();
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

async fn project(url: &str, claim: ClaimId, evaluated_at: ExactTimestamp) {
    let validations = [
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
        let (verdict, reason) = if kind == ValidatorKind::Expiry && evaluated_at >= time(10) {
            (ValidatorVerdict::Unknown, ReasonCode::ClaimExpired)
        } else {
            (ValidatorVerdict::Support, reason)
        };
        BoundValidatorResult::new(
            ValidationTarget::claim(claim),
            evaluated_at,
            ValidatorResult::new(kind, verdict, [reason]).unwrap(),
        )
    })
    .collect();
    let mut repository = PostgresProjectionRepository::new(connect(url).await);
    let projected = repository
        .project_key(
            ProjectKeyRequest::new(
                claim_context(),
                StarterProjectionTarget::new(
                    entity(15),
                    Predicate::new("traversable").unwrap(),
                    scope(),
                    StarterProfile::TraversableV1,
                    evaluated_at,
                ),
                validations,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(projected.status(), ProjectKeyStatus::Changed);
}
async fn append_claim(url: &str) -> ClaimId {
    let claim = ClaimId::from_bytes(id(56).into_bytes()).unwrap();
    let provenance = ClaimProvenance::new(
        EventId::from_bytes(id(1).into_bytes()).unwrap(),
        ActorId::from_bytes(id(4).into_bytes()).unwrap(),
        Proposer::Service(ProposerVersion::new("world-fixture/v1").unwrap()),
    );
    let new = NewClaim::new(
        claim,
        ClaimProposition::new(
            entity(15),
            Predicate::new("traversable").unwrap(),
            ScalarValue::Boolean(false),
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
    let mut store = ClaimStore::open_local_candidate(url, claim_context())
        .await
        .unwrap();
    store.append_claim(&new).await.unwrap();
    let edge = NewClaimEvidenceRelation::new(
        EdgeId::from_bytes(id(76).into_bytes()).unwrap(),
        claim,
        EventEvidenceReferenceKey::new(EventId::from_bytes(id(1).into_bytes()).unwrap(), 1)
            .unwrap(),
        EvidenceRelationKind::DerivedFrom,
        EdgeProvenance::new(provenance, None),
        EdgeScope::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            SiteId::from_bytes(id(3).into_bytes()).unwrap(),
            ScopeValue::new("fixture").unwrap(),
        ),
        StructuredValue::empty(),
    );
    store.append_claim_evidence_relation(&edge).await.unwrap();
    claim
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn inspector_world_populated_legacy_projection_allows_current_model_subject() {
    let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    seed(&url, &admin_url).await;
    let claim = append_claim(&url).await;
    project(&url, claim, time(5)).await;
    let admin = connect(&admin_url).await;
    for (actor, kind) in [(id(80), "SERVICE"), (id(81), "MODEL")] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4::text,ARRAY['fixture'])", &[&id(2), &id(3), &actor, &kind]).await.unwrap();
    }
    let context = LocalHomewalkContext::new(
        id(2),
        id(3),
        id(80),
        "fixture",
        "inspector-world-populated",
        engram_core::proto::PrivacyClass::SensitivePersonal,
        &[],
    )
    .unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &url,
        context.clone(),
        legacy_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            id(81),
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let profile = WorldMemoryProfile::decode_exact(
        include_bytes!("../../../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap();
    let ownership = Arc::new(OwnershipStore::test_candidate(
        &url,
        id(2),
        id(3),
        id(80),
        "fixture",
    ));
    let owner = InstalledWorldReadOwner::new(store, secret, id(81), profile, None);
    let inspector = PostgresInspectorData::with_world_owner(ownership, scope(), owner).unwrap();
    let view = inspector
        .read_world(request(InspectorWorldMode::Current, time(5)))
        .await
        .expect("current MODEL MemoryRead subject consumes actual legacy canonical dependencies");
    assert_eq!(view.entries().len(), 1);
    assert_eq!(
        view.entries()[0].revision().unwrap().projection_revision(),
        1
    );
    assert_eq!(
        view.entries()[0]
            .snapshot()
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert_eq!(
        view.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    let mut revoker = HomewalkAdmissionStore::open_local_candidate(
        &url,
        context,
        legacy_registrations(),
        policy(),
    )
    .await
    .unwrap();
    revoker.revoke(grant.grant_id()).await.unwrap();
    assert!(matches!(
        inspector
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::AccessDenied)
    ));
}

struct PopulatedFixture {
    url: String,
    admin: Client,
    claim: ClaimId,
    context: LocalHomewalkContext,
    model_secret: String,
}
impl PopulatedFixture {
    async fn new() -> Self {
        let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
        let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
        seed(&url, &admin_url).await;
        let claim = append_claim(&url).await;
        project(&url, claim, time(5)).await;
        let admin = connect(&admin_url).await;
        for (actor, kind) in [(id(80), "SERVICE"), (id(81), "MODEL"), (id(82), "MODEL")] {
            admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4::text,ARRAY['fixture'])", &[&id(2), &id(3), &actor, &kind]).await.unwrap();
        }
        let context = LocalHomewalkContext::new(
            id(2),
            id(3),
            id(80),
            "fixture",
            "inspector-world-populated",
            engram_core::proto::PrivacyClass::SensitivePersonal,
            &[],
        )
        .unwrap();
        let mut owner = HomewalkAdmissionStore::open_local_candidate(
            &url,
            context.clone(),
            legacy_registrations(),
            policy(),
        )
        .await
        .unwrap();
        let grant = owner
            .issue(
                id(81),
                SourceRole::Model,
                CapabilityKind::MemoryRead,
                Duration::from_mins(1),
            )
            .await
            .unwrap();
        Self {
            url,
            admin,
            claim,
            context,
            model_secret: grant.secret().expose_header(),
        }
    }
    async fn reader(
        &self,
        secret: &str,
        expected_subject: Uuid,
        server_operator: Uuid,
        server_scope: ClaimScope,
        registrations: &'static [engram_core::event::EventSchemaRegistration<'static>],
    ) -> PostgresInspectorData {
        let store = HomewalkAdmissionStore::open_local_candidate(
            &self.url,
            self.context.clone(),
            registrations,
            policy(),
        )
        .await
        .unwrap();
        let profile = WorldMemoryProfile::decode_exact(
            include_bytes!("../../../../../config/demo/world-memory-profile.json").to_vec(),
        )
        .unwrap();
        let owner = InstalledWorldReadOwner::new(
            store,
            CapabilitySecret::from_header(secret).unwrap(),
            expected_subject,
            profile,
            None,
        );
        PostgresInspectorData::with_world_owner(
            Arc::new(OwnershipStore::test_candidate(
                &self.url,
                id(2),
                id(3),
                server_operator,
                "fixture",
            )),
            server_scope,
            owner,
        )
        .unwrap()
    }
    async fn canonical_rows(&self) -> Vec<String> {
        self.admin.query("SELECT concat_ws(':', (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.claim_edges), (SELECT count(*) FROM engram.belief_history), (SELECT count(*) FROM engram.belief_projection_outbox)), (SELECT string_agg(encode(canonical_v1_bytes,'hex'),',' ORDER BY projection_revision) FROM engram.belief_history)", &[]).await.unwrap().into_iter().flat_map(|row| [row.get::<_, String>(0), row.get::<_, String>(1)]).collect()
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "keep current, historical and atomic-diff assertions against the same real projection history together"
)]
async fn inspector_world_populated_modes_preserve_exact_history_and_halfopen_time() {
    let fixture = PopulatedFixture::new().await;
    let inspector = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    let first = inspector
        .read_world(request(InspectorWorldMode::Current, time(5)))
        .await
        .unwrap();
    assert!(first.before_entries().is_none());
    let revision = first.entries()[0].revision().unwrap();
    let first_cut = revision.recorded_at();
    let first_id = revision.belief_history_id();
    assert_eq!(revision.projection_revision(), 1);
    project(&fixture.url, fixture.claim, time(15)).await;
    let second = inspector
        .read_world(request(InspectorWorldMode::Current, time(15)))
        .await
        .unwrap();
    let revision = second.entries()[0].revision().unwrap();
    let second_cut = revision.recorded_at();
    let second_id = revision.belief_history_id();
    assert!(first_cut < second_cut);
    assert_ne!(first_id, second_id);
    assert_eq!(revision.projection_revision(), 2);
    assert!(second.entries()[0].snapshot().unwrap().selected().is_none());
    let unchanged = fixture.canonical_rows().await;

    let history = inspector
        .read_world(request(
            InspectorWorldMode::RecordedThrough(first_cut),
            time(5),
        ))
        .await
        .unwrap();
    assert!(history.before_entries().is_none());
    assert_eq!(
        history.entries()[0].revision().unwrap().belief_history_id(),
        first_id
    );
    assert_eq!(
        history.entries()[0]
            .snapshot()
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    let before_first = if first_cut.nanos() == 0 {
        ExactTimestamp::new(first_cut.seconds() - 1, 999_999_999).unwrap()
    } else {
        ExactTimestamp::new(first_cut.seconds(), first_cut.nanos() - 1).unwrap()
    };
    let absent = inspector
        .read_world(request(
            InspectorWorldMode::RecordedThrough(before_first),
            time(5),
        ))
        .await
        .unwrap();
    assert!(absent.entries()[0].revision().is_none());
    let edge = inspector
        .read_world(request(
            InspectorWorldMode::Diff {
                before: before_first,
                after: first_cut,
            },
            time(5),
        ))
        .await
        .unwrap();
    assert!(edge.before_entries().unwrap()[0].revision().is_none());
    assert_eq!(
        edge.entries()[0].revision().unwrap().belief_history_id(),
        first_id
    );

    let diff = inspector
        .read_world(request(
            InspectorWorldMode::Diff {
                before: first_cut,
                after: second_cut,
            },
            time(5),
        ))
        .await
        .unwrap();
    assert_eq!(
        diff.before_entries().unwrap()[0]
            .revision()
            .unwrap()
            .belief_history_id(),
        first_id
    );
    assert_eq!(
        diff.entries()[0].revision().unwrap().belief_history_id(),
        second_id
    );
    assert_eq!(
        diff.before_entries().unwrap()[0]
            .snapshot()
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert_eq!(
        diff.entries()[0]
            .snapshot()
            .unwrap()
            .selected()
            .unwrap()
            .value(),
        &ScalarValue::Boolean(false)
    );
    assert!(diff.read_at() >= second_cut);
    assert_eq!(
        diff.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    let halfopen = inspector
        .read_world(request(InspectorWorldMode::Current, time(10)))
        .await
        .unwrap();
    assert!(halfopen.entries()[0]
        .snapshot()
        .unwrap()
        .selected()
        .is_none());
    let before_world = inspector
        .read_world(request(InspectorWorldMode::Current, time(-1)))
        .await
        .unwrap();
    assert!(before_world.entries()[0].revision().is_some());
    assert!(before_world.entries()[0].snapshot().is_none());
    assert_eq!(fixture.canonical_rows().await, unchanged);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "keep independent substitution controls and unchanged canonical-state assertions together"
)]
async fn inspector_world_populated_read_rejects_subject_operator_scope_and_registry_substitution() {
    let fixture = PopulatedFixture::new().await;
    let valid = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    assert_eq!(
        valid
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await
            .unwrap()
            .entries()[0]
            .revision()
            .unwrap()
            .projection_revision(),
        1
    );
    let unchanged = fixture.canonical_rows().await;
    let wrong_subject = fixture
        .reader(
            &fixture.model_secret,
            id(82),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    assert!(matches!(
        wrong_subject
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::AccessDenied)
    ));
    let wrong_operator = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(81),
            scope(),
            legacy_registrations(),
        )
        .await;
    assert!(matches!(
        wrong_operator
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::AccessDenied)
    ));
    let mut issuer = HomewalkAdmissionStore::open_local_candidate(
        &fixture.url,
        fixture.context.clone(),
        legacy_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let operator_grant = issuer
        .issue(
            id(80),
            SourceRole::Bridge,
            CapabilityKind::MemoryRead,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let operator_secret = fixture
        .reader(
            &operator_grant.secret().expose_header(),
            id(81),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    assert!(matches!(
        operator_secret
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::AccessDenied)
    ));
    let wrong_scope = ClaimScope::new(
        SiteId::from_bytes(id(3).into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(id(2).into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SiteInternal,
    )
    .unwrap();
    let wrong_scope = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            wrong_scope,
            legacy_registrations(),
        )
        .await;
    assert!(matches!(
        wrong_scope
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::AccessDenied)
    ));
    // The same golden Event retains its original one-entry schema receipt.
    // Installing the different Homewalk registry must not reinterpret that receipt.
    let wrong_registry = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            scope(),
            source_schema_registrations(),
        )
        .await;
    assert!(matches!(
        wrong_registry
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await,
        Err(InspectorWorldError::Database)
    ));
    assert_eq!(fixture.canonical_rows().await, unchanged);
    assert!(valid
        .read_world(request(InspectorWorldMode::Current, time(5)))
        .await
        .is_ok());
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "keep corruption, canonical control, owner refusal and restoration assertions ordered together"
)]
async fn inspector_world_reopens_exact_source_integrity_before_releasing_populated_read() {
    let mut fixture = PopulatedFixture::new().await;
    let inspector = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    let mixed_request = || {
        InspectorWorldRequest::new(
            vec![
                InspectorWorldKey::new(entity(15), StarterProfile::OwnedByV1),
                InspectorWorldKey::new(entity(15), StarterProfile::TraversableV1),
            ],
            time(5),
            InspectorWorldMode::Current,
            32,
            1_048_576,
            vec![],
        )
        .unwrap()
    };
    let pristine = inspector.read_world(mixed_request()).await.unwrap();
    assert_eq!(pristine.entries().len(), 2);
    assert!(pristine.entries()[0].revision().is_none());
    let history_id = pristine.entries()[1]
        .revision()
        .unwrap()
        .belief_history_id();
    let canonical_before = fixture.canonical_rows().await;
    let original: Vec<u8> = fixture
        .admin
        .query_one(
            "SELECT integrity_receipt FROM engram.event_admission_records WHERE event_id=$1",
            &[&id(1)],
        )
        .await
        .unwrap()
        .get(0);
    // The original receipt encodes version, integrity-profile hash, exact-wire
    // hash, content hash, key and signing time. Alter only the profile hash:
    // preserve the version, length and SQL exact-protobuf-hash CHECK.
    assert_eq!(original.len(), 125);
    let mut corrupted = original.clone();
    corrupted[1] ^= 1;
    let tx = fixture.admin.transaction().await.unwrap();
    // Disposable hostile-storage probe only, never a canonical writer or an
    // admission shortcut. The source wire, Claim and projection stay untouched.
    tx.batch_execute("SET LOCAL session_replication_role=replica")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            "UPDATE engram.event_admission_records SET integrity_receipt=$1 WHERE event_id=$2",
            &[&corrupted, &id(1)]
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();

    let mut canonical_reader = connect(&fixture.url).await;
    let canonical_result = engram_projection_engine::read_world_memory(
        &mut canonical_reader,
        &engram_projection_engine::WorldReadRequest::new(
            claim_context(),
            vec![StarterProjectionTarget::new(
                entity(15),
                Predicate::new("traversable").unwrap(),
                scope(),
                StarterProfile::TraversableV1,
                time(5),
            )],
            engram_projection_engine::RebuildPoint::Current,
        )
        .unwrap(),
    )
    .await;
    let denied = inspector.read_world(mixed_request()).await;
    let tx = fixture.admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL session_replication_role=replica")
        .await
        .unwrap();
    assert_eq!(
        tx.execute(
            "UPDATE engram.event_admission_records SET integrity_receipt=$1 WHERE event_id=$2",
            &[&original, &id(1)]
        )
        .await
        .unwrap(),
        1
    );
    tx.commit().await.unwrap();
    // Restore before checking either result. This control proves that the
    // added current source reopening, not generic replay alone, refuses it.
    assert_eq!(
        canonical_result.unwrap().entries()[0]
            .revision()
            .unwrap()
            .belief_history_id(),
        history_id
    );
    assert!(matches!(denied, Err(InspectorWorldError::Database)));
    assert_eq!(fixture.canonical_rows().await, canonical_before);
    let restored = inspector.read_world(mixed_request()).await.unwrap();
    assert_eq!(restored.entries().len(), 2);
    assert!(restored.entries()[0].revision().is_none());
    assert_eq!(
        restored.entries()[1]
            .revision()
            .unwrap()
            .belief_history_id(),
        history_id
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "Keep live-grant observation, exact expiry, gate cleanup and final denial in one ordered race"
)]
async fn inspector_world_grant_expiry_during_canonical_read_discards_buffered_projection() {
    let fixture = PopulatedFixture::new().await;
    let control = fixture
        .reader(
            &fixture.model_secret,
            id(81),
            id(80),
            scope(),
            legacy_registrations(),
        )
        .await;
    assert_eq!(
        control
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await
            .unwrap()
            .entries()[0]
            .revision()
            .unwrap()
            .projection_revision(),
        1
    );
    let baseline = fixture.canonical_rows().await;
    let gate = connect(&std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap()).await;
    let gate_pid: i32 = gate
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    fixture
        .admin
        .batch_execute(
            "CREATE FUNCTION public.inspector_world_expiry_gate() RETURNS boolean
         LANGUAGE plpgsql VOLATILE AS $$ BEGIN
           IF current_setting('application_name') = 'inspector-world-expiry-reader' THEN
             PERFORM pg_advisory_xact_lock(7107002);
           END IF;
           RETURN true;
         END $$;
         CREATE POLICY inspector_world_expiry_pause ON engram.entities
           AS RESTRICTIVE FOR SELECT TO engram_app
           USING (public.inspector_world_expiry_gate())",
        )
        .await
        .unwrap();
    gate.query_one("SELECT pg_advisory_lock(7107002)", &[])
        .await
        .unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &fixture.url,
        fixture.context.clone(),
        legacy_registrations(),
        policy(),
    )
    .await
    .unwrap();
    // Issue after all scheduling setup. Expiry is the real owner's database
    // clock decision, never a mutated grant or a simulated timestamp.
    let grant = store
        .issue(
            id(81),
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    let grant_id = grant.grant_id();
    let profile = WorldMemoryProfile::decode_exact(
        include_bytes!("../../../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap();
    let owner = InstalledWorldReadOwner::new(
        store,
        CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap(),
        id(81),
        profile,
        None,
    );
    let separator = if fixture.url.contains('?') { '&' } else { '?' };
    let reader_url = format!(
        "{}{separator}application_name=inspector-world-expiry-reader",
        fixture.url
    );
    let inspector = PostgresInspectorData::with_world_owner(
        Arc::new(OwnershipStore::test_candidate(
            &reader_url,
            id(2),
            id(3),
            id(80),
            "fixture",
        )),
        scope(),
        owner,
    )
    .unwrap();
    let mut reading = tokio::spawn(async move {
        inspector
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await
    });
    let paused_live = tokio::time::timeout(Duration::from_millis(1_500), async {
        loop {
            let row = fixture.admin.query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity a WHERE a.application_name='inspector-world-expiry-reader' AND $1=ANY(pg_blocking_pids(a.pid))), expires_at>clock_timestamp() FROM engram.homewalk_capability_grants WHERE grant_id=$2",
                &[&gate_pid, &grant_id],
            ).await.unwrap();
            let paused: bool = row.get(0);
            let live: bool = row.get(1);
            if paused || !live { break paused && live; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await;
    let expired = if matches!(paused_live, Ok(true)) {
        tokio::time::timeout(Duration::from_secs(4), async {
            loop {
                let expired: bool = fixture.admin.query_one(
                    "SELECT clock_timestamp()>=expires_at FROM engram.homewalk_capability_grants WHERE grant_id=$1", &[&grant_id],
                ).await.unwrap().get(0);
                if expired { break; }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.is_ok()
    } else {
        false
    };
    // Release and clean up before asserting observations or the returned view.
    // A test that never reached the callback with a live grant is not evidence.
    gate.query_one("SELECT pg_advisory_unlock(7107002)", &[])
        .await
        .unwrap();
    let result = tokio::time::timeout(Duration::from_secs(5), &mut reading).await;
    if result.is_err() {
        reading.abort();
        let _ = reading.await;
    }
    fixture
        .admin
        .batch_execute(
            "DROP POLICY inspector_world_expiry_pause ON engram.entities;
         DROP FUNCTION public.inspector_world_expiry_gate()",
        )
        .await
        .unwrap();
    assert!(
        matches!(paused_live, Ok(true)),
        "canonical reader must reach its observed database gate while MemoryRead is still live"
    );
    assert!(
        expired,
        "real database clock must reach the issued grant expiry before release"
    );
    assert!(
        matches!(result, Ok(Ok(Err(InspectorWorldError::AccessDenied)))),
        "final current check must discard the buffered view, not time out or report Database"
    );
    assert_eq!(fixture.canonical_rows().await, baseline);
    assert_eq!(
        control
            .read_world(request(InspectorWorldMode::Current, time(5)))
            .await
            .unwrap()
            .entries()[0]
            .revision()
            .unwrap()
            .projection_revision(),
        1
    );
}
