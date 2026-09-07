//! Actual admitted sources and canonical Claims; no Homewalk qualification.

use std::fmt::Write as _;
use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::claim::{
    Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::event::{
    EventSchemaRegistration, SchemaAdmission, evidence_object_schema_registration,
};
use engram_core::homewalk_admission::{review_schema_registration, source_schema_registrations};
use engram_core::proto::{EventEnvelope, EvidenceObject};
use engram_core::signature::{KeyValidity, SigningKeyRecord, VerificationKeyRecord, sign, verify};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::claims::{ClaimStore, ClaimStoreContext};
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionStore, LocalHomewalkContext, SourceRole,
};
use engram_projection_engine::{
    PostgresProjectionRepository, ProjectKeyRequest, ProjectKeyStatus, ProjectionRepository,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::{
    contract::ValidatorVerdict,
    integrity::{validate_source_registration, validate_source_signature},
    schema::{SchemaInput, validate_schema},
    simple_temporal::validate_expiry,
};
use prost::Message as _;
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

const GOLDEN: &[u8] = include_bytes!("../../../tests/fixtures/golden_event.pb");

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn homewalk_generic_supports_cannot_project_without_source_qualification() {
    let mut fixture = Fixture::new().await;
    let legacy = fixture.append(false, 40, 15).await;
    let mut projector =
        PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await);
    let result = projector
        .project_key(request(&legacy, &fixture.legacy))
        .await
        .unwrap();
    assert_eq!(result.status(), ProjectKeyStatus::Changed);
    let baseline = projection_counts(&fixture.admin).await;
    assert_eq!(baseline, [1, 1, 1]);
    let unqualified = fixture.append(true, 41, 17).await;
    let result = projector
        .project_key(request(&unqualified, &fixture.homewalk))
        .await;
    assert!(
        result.is_err(),
        "four true generic Supports do not qualify an admitted Homewalk source: {result:?}"
    );
    assert_eq!(projection_counts(&fixture.admin).await, baseline);
}

struct Fixture {
    admin: Client,
    claims: ClaimStore,
    legacy: Vec<u8>,
    homewalk: Vec<u8>,
}
impl Fixture {
    async fn new() -> Self {
        let admin = connect("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").await;
        admin.batch_execute(&format!(
            "INSERT INTO engram.tenants (tenant_id,display_name) VALUES ('{}','Projection guard fixture');
             INSERT INTO engram.sites (tenant_id,site_id,display_name,purpose_scope) VALUES ('{}','{}','Projection guard fixture',ARRAY['fixture']);
             INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES
             ('{}','{}','{}','SERVICE',ARRAY['fixture']),('{}','{}','{}','HUMAN',ARRAY['fixture'])",
             id(2),id(2),id(3),id(2),id(3),id(4),id(2),id(3),id(21)
        )).await.unwrap();
        admin.batch_execute(&format!("SET engram.tenant_id = '{}'; SET engram.site_id = '{}'; SET engram.actor_id = '{}'; SET engram.purpose = 'fixture'",id(2),id(3),id(4))).await.unwrap();
        for entity in [15, 16, 17] {
            admin.execute("INSERT INTO engram.entities (tenant_id,site_id,entity_id,entity_type,canonical_name,status,privacy_scope,purpose_scope) VALUES ($1,$2,$3,'OBJECT','Projection guard fixture','ACTIVE',ARRAY['SENSITIVE_PERSONAL'],ARRAY['fixture'])", &[&id(2),&id(3),&id(entity)]).await.unwrap();
        }
        let url = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
        let legacy = signed_source(false);
        let homewalk = signed_source(true);
        let mut ledger = SiteEventLedger::open_local_candidate(
            &url,
            SiteEventContext::new(id(2), id(3), id(4), "fixture").unwrap(),
            source_schema_registrations(),
            policy(),
        )
        .await
        .unwrap();
        assert!(matches!(
            ledger
                .append_local_candidate_batch(&[&legacy])
                .await
                .unwrap()
                .results[0]
                .disposition,
            EventAppendDisposition::Accepted(_)
        ));
        let local = LocalHomewalkContext::new(
            id(2),
            id(3),
            id(4),
            "fixture",
            "homewalk-projection-fixture",
            engram_core::proto::PrivacyClass::SensitivePersonal,
            &[],
        )
        .unwrap();
        let mut receiver = HomewalkAdmissionStore::open_local_candidate(
            &url,
            local,
            source_schema_registrations(),
            policy(),
        )
        .await
        .unwrap();
        let grant = receiver
            .issue(
                id(21),
                SourceRole::Human,
                CapabilityKind::Review,
                Duration::from_mins(5),
            )
            .await
            .unwrap();
        assert!(matches!(
            receiver
                .append_source(grant.secret(), CapabilityKind::Review, &homewalk)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Accepted(_)
        ));
        let claims = ClaimStore::open_local_candidate(&url, context())
            .await
            .unwrap();
        Self {
            admin,
            claims,
            legacy,
            homewalk,
        }
    }

    async fn append(&mut self, homewalk: bool, claim: u8, subject: u8) -> Claim {
        let source = EventEnvelope::decode(if homewalk {
            self.homewalk.as_slice()
        } else {
            self.legacy.as_slice()
        })
        .unwrap();
        let version = ProposerVersion::new("homewalk-projection-guard-fixture/v1").unwrap();
        let proposer = if homewalk {
            Proposer::Human(version)
        } else {
            Proposer::Service(version)
        };
        let candidate = NewClaim::new(
            ClaimId::from_bytes(id(claim).into_bytes()).unwrap(),
            ClaimProposition::new(
                entity(subject),
                Predicate::new("owned_by").unwrap(),
                ScalarValue::Entity(entity(16)),
                None,
            ),
            WorldValidInterval::new(time(0), Some(time(10))).unwrap(),
            ClaimProvenance::new(
                EventId::from_bytes(source.event_id.try_into().unwrap()).unwrap(),
                ActorId::from_bytes(source.source_actor_id.try_into().unwrap()).unwrap(),
                proposer,
            ),
            scope(),
            EmbodimentConstraints::new(vec![]).unwrap(),
            None,
            Probability::new(0.8).unwrap(),
            ClaimStatus::Proposed,
            StructuredValue::empty(),
        )
        .unwrap();
        if homewalk {
            let mut human_store = ClaimStore::open_local_candidate(
                &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
                ClaimStoreContext::new(id(2), id(3), id(21), "fixture").unwrap(),
            )
            .await
            .unwrap();
            human_store.append_claim(&candidate).await.unwrap();
        } else {
            self.claims.append_claim(&candidate).await.unwrap();
        }
        self.claims
            .get_canonical_claim(candidate.claim_id())
            .await
            .unwrap()
            .unwrap()
    }
}

fn signed_source(homewalk: bool) -> Vec<u8> {
    let mut event = EventEnvelope::decode(GOLDEN).unwrap();
    event.event_id = id(if homewalk { 31 } else { 30 }).as_bytes().to_vec();
    event.source_actor_id = id(if homewalk { 21 } else { 4 }).as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.causal_parent_ids.clear();
    event.evidence_refs.clear();
    event.content_hash.clear();
    event.signature = None;
    let registration: EventSchemaRegistration<'_> = if homewalk {
        review_schema_registration()
    } else {
        evidence_object_schema_registration()
    };
    let payload = event.payload.as_mut().unwrap();
    if homewalk {
        let corpus: serde_json::Value = serde_json::from_str(include_str!(
            "../../../specs/homewalk-demo/v1/fixtures/commands.json"
        ))
        .unwrap();
        payload.value = unhex(
            corpus["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["kind"] == "review" && c["name"] == "new")
                .unwrap()["wire_hex"]
                .as_str()
                .unwrap(),
        );
    } else {
        let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
        object.source_actor_id = event.source_actor_id.clone();
        payload.value = object.encode_to_vec();
    }
    payload.type_url = registration.payload_type_url.into();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    let wire = event.encode_to_vec();
    let key = signing_key(if homewalk { 21 } else { 4 });
    sign(
        &SchemaAdmission::new(&[registration])
            .unwrap()
            .decode(&wire)
            .unwrap(),
        &SigningKeyRecord::new(&key, validity()),
    )
    .unwrap()
    .wire()
    .to_vec()
}

fn policy() -> SourceAdmissionPolicySnapshot {
    let mut value: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    let mut types: Vec<_> = source_schema_registrations()
        .iter()
        .map(|r| r.event_type)
        .collect();
    types.sort_unstable();
    value["sources"]=serde_json::Value::Array([4,21].into_iter().map(|actor| {
        let mut key=String::new(); for byte in signing_key(actor).verifying_key().as_bytes() {write!(key,"{byte:02x}").unwrap();}
        serde_json::json!({"tenant_id":id(2).simple().to_string(),"site_id":id(3).simple().to_string(),"source_actor_id":id(actor).simple().to_string(),"allowed_event_types":types,"keys":[{"public_key":key,"not_before":{"seconds":1_700_000_000_i64,"nanos":0},"not_after":{"seconds":1_900_000_000_i64,"nanos":0},"lifecycle":"ACTIVE"}]})
    }).collect());
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&value).unwrap().into_boxed_slice())
        .unwrap()
}

fn request(claim: &Claim, wire: &[u8]) -> ProjectKeyRequest {
    let admission = SchemaAdmission::new(source_schema_registrations()).unwrap();
    let matched = policy().evaluate(admission.decode(wire).unwrap()).unwrap();
    let source = EventEnvelope::decode(wire).unwrap();
    let signer = if source.source_actor_id == id(21).as_bytes() {
        21
    } else {
        4
    };
    let key = signing_key(signer).verifying_key();
    let verified = verify(
        admission.decode(wire).unwrap(),
        &VerificationKeyRecord::new(&key, validity()),
    )
    .unwrap();
    let results = [
        validate_schema(SchemaInput::Validated(claim)),
        validate_source_signature(claim, Some(Ok(&verified))),
        validate_source_registration(claim, Some(Ok(&matched))),
        validate_expiry(claim, time(5)),
    ];
    assert!(
        results
            .iter()
            .all(|r| r.verdict() == ValidatorVerdict::Support)
    );
    ProjectKeyRequest::new(
        context(),
        StarterProjectionTarget::new(
            claim.proposition().subject(),
            Predicate::new("owned_by").unwrap(),
            scope(),
            StarterProfile::OwnedByV1,
            time(5),
        ),
        results
            .into_iter()
            .map(|result| {
                BoundValidatorResult::new(
                    ValidationTarget::claim(claim.claim_id()),
                    time(5),
                    result,
                )
            })
            .collect(),
    )
    .unwrap()
}

async fn projection_counts(admin: &Client) -> [i64; 3] {
    let row=admin.query_one("SELECT (SELECT count(*) FROM engram.beliefs_current),(SELECT count(*) FROM engram.belief_history),(SELECT count(*) FROM engram.belief_projection_outbox)",&[]).await.unwrap();
    [row.get(0), row.get(1), row.get(2)]
}
async fn connect(variable: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(&std::env::var(variable).unwrap(), NoTls)
        .await
        .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}
fn id(suffix: u8) -> Uuid {
    Uuid::parse_str(&format!("01989abc-0000-7000-8000-{suffix:012x}")).unwrap()
}
fn entity(suffix: u8) -> EntityId {
    EntityId::from_bytes(id(suffix).into_bytes()).unwrap()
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
        ScopeValue::new("fixture").unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap()
}
fn signing_key(actor: u8) -> SigningKey {
    SigningKey::from_bytes(&[actor; 32])
}
fn validity() -> KeyValidity {
    KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap()
}
fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}
