//! Actual source admission for a new HUMAN decision, before semantic consumption.
use super::*;
use engram_core::homewalk_image_teaching::image_teaching_schema_registrations;
use engram_core::proto::Scope;
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::{ImageTeachingAdmissionStore, IssuedCapability};

#[path = "../../../../tests/fixtures/homewalk_image_teaching.rs"]
mod intent;

fn image_policy(actor: Uuid) -> SourceAdmissionPolicySnapshot {
    let base = model_policy(actor);
    let mut body: serde_json::Value = serde_json::from_slice(base.exact_bytes()).unwrap();
    // The common single-source policy builder creates no model or grant. This
    // policy permits only the new HUMAN event type for the actual HUMAN actor.
    body["sources"][0]["allowed_event_types"] =
        serde_json::json!([image_teaching_schema_registrations()[0].event_type]);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

struct Fixture {
    database: String,
    admin: tokio_postgres::Client,
    human: Uuid,
    operator: HomewalkAdmissionStore<'static>,
    receiver: ImageTeachingAdmissionStore,
    grant: IssuedCapability,
}

async fn fixture() -> Fixture {
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    let human = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'HUMAN',ARRAY['fixture'])",
        &[&uuid("01989abc-0000-7000-8000-000000000002"),&uuid("01989abc-0000-7000-8000-000000000003"),&human]).await.unwrap();
    let mut operator = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        image_policy(human),
    )
    .await
    .unwrap();
    let grant = operator
        .issue(
            human,
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_mins(5),
        )
        .await
        .unwrap();
    let receiver = ImageTeachingAdmissionStore::open_local_candidate(
        &database,
        context(),
        image_policy(human),
    )
    .await
    .unwrap();
    Fixture {
        database,
        admin,
        human,
        operator,
        receiver,
        grant,
    }
}

fn assertion_event(actor: Uuid) -> EventEnvelope {
    let mut event = EventEnvelope::decode(
        include_bytes!("../../../../tests/fixtures/golden_event.pb").as_slice(),
    )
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
    let mut teaching = intent::assertion();
    teaching.scope = Some(Scope {
        tenant_id: event.tenant_id.clone(),
        site_id: event.site_id.clone(),
        purpose: "fixture".into(),
        privacy_class: event.privacy_class,
        ..Scope::default()
    });
    let schema = image_teaching_schema_registrations()[0];
    event.event_type = schema.event_type.into();
    event.schema_version = schema.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: schema.payload_type_url.into(),
        value: teaching.encode_to_vec(),
    });
    event
}

#[tokio::test]
#[ignore = "dedicated migrated PostgreSQL source admission"]
async fn image_teaching_source_preserves_exact_human_intent_and_retry() {
    let mut f = fixture().await;
    let wire = sign_synthetic_event(
        assertion_event(f.human),
        image_teaching_schema_registrations()[0],
    );
    let event_id =
        Uuid::from_slice(&EventEnvelope::decode(wire.as_slice()).unwrap().event_id).unwrap();
    let first = f
        .receiver
        .append_image_teaching(f.grant.secret(), &wire)
        .await
        .unwrap();
    assert_eq!(first.event_id, Some(event_id));
    assert!(matches!(
        first.disposition,
        EventAppendDisposition::Accepted(_)
    ));
    assert!(matches!(
        f.receiver
            .append_image_teaching(f.grant.secret(), &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    drop(f.receiver);
    f.receiver = ImageTeachingAdmissionStore::open_local_candidate(
        &f.database,
        context(),
        image_policy(f.human),
    )
    .await
    .unwrap();
    assert!(matches!(
        f.receiver
            .append_image_teaching(f.grant.secret(), &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    let row = f.admin.query_one("SELECT (SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current), (SELECT count(*) FROM engram.entity_aliases)", &[&event_id]).await.unwrap();
    assert_eq!(row.get::<_, Vec<u8>>(0), wire);
    for index in 1..4 {
        assert_eq!(row.get::<_, i64>(index), 0);
    }
    f.operator.revoke(f.grant.grant_id()).await.unwrap();
    assert_eq!(
        f.receiver
            .append_image_teaching(f.grant.secret(), &wire)
            .await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
}
