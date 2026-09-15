//! Actual source admission for a new HUMAN decision, before semantic consumption.
use super::*;
use engram_core::homewalk_image_correction::image_correction_schema_registrations;
use engram_core::homewalk_image_teaching::image_teaching_schema_registrations;
use engram_core::proto::Scope;
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::{
    ImageCorrectionAdmissionStore, ImageTeachingAdmissionStore, IssuedCapability,
};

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
    fixture_with_policy(image_policy).await
}

async fn fixture_with_policy(policy: fn(Uuid) -> SourceAdmissionPolicySnapshot) -> Fixture {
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
        policy(human),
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
    let receiver =
        ImageTeachingAdmissionStore::open_local_candidate(&database, context(), policy(human))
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

fn correction_policy(actor: Uuid) -> SourceAdmissionPolicySnapshot {
    let mut body: serde_json::Value =
        serde_json::from_slice(image_policy(actor).exact_bytes()).unwrap();
    body["sources"][0]["allowed_event_types"] = serde_json::json!([
        image_teaching_schema_registrations()[0].event_type,
        image_correction_schema_registrations()[0].event_type,
    ]);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

#[tokio::test]
#[ignore = "dedicated migrated PostgreSQL source admission"]
async fn image_correction_source_uses_explicit_policy_and_current_review() {
    use engram_core::proto::{
        scalar_value::Value, CorrectionAssertion, HomewalkHumanImageCorrection, ScalarValue,
    };
    let mut f = fixture_with_policy(correction_policy).await;
    let mut event = assertion_event(f.human);
    let original = engram_core::proto::HomewalkHumanImageTeaching::decode(
        event.payload.as_ref().unwrap().value.as_slice(),
    )
    .unwrap();
    let intent = HomewalkHumanImageCorrection {
        contract_version: "engram.homewalk-human-image-correction/v1".into(),
        scope: original.scope,
        source_import_id: original.source_import_id,
        source_import_request_sha256: original.source_import_request_sha256,
        image_assertion_event_id: Uuid::now_v7().as_bytes().to_vec(),
        target_claim_id: Uuid::now_v7().as_bytes().to_vec(),
        correction: Some(CorrectionAssertion {
            subject_entity_id: Uuid::now_v7().as_bytes().to_vec(),
            predicate: "normal_location".into(),
            corrected_value: Some(ScalarValue {
                value: Some(Value::EntityId(Uuid::now_v7().as_bytes().to_vec())),
            }),
        }),
        world_valid_time: original.world_valid_time,
        initial_confidence: Some(0.0),
        reason: "I selected the wrong usual storage place.".into(),
    };
    let schema = image_correction_schema_registrations()[0];
    event.event_type = schema.event_type.into();
    event.schema_version = schema.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: schema.payload_type_url.into(),
        value: intent.encode_to_vec(),
    });
    let wire = sign_synthetic_event(event, schema);
    assert_eq!(
        f.receiver
            .append_image_teaching(f.grant.secret(), &wire)
            .await,
        Err(HomewalkAdmissionError::InvalidEnvelope)
    );
    let mut receiver = ImageCorrectionAdmissionStore::open_local_candidate(
        &f.database,
        context(),
        correction_policy(f.human),
    )
    .await
    .unwrap();
    let first = receiver
        .append_image_correction(f.grant.secret(), &wire)
        .await
        .unwrap();
    assert!(matches!(
        first.disposition,
        EventAppendDisposition::Accepted(_)
    ));
    drop(receiver);
    let mut receiver = ImageCorrectionAdmissionStore::open_local_candidate(
        &f.database,
        context(),
        correction_policy(f.human),
    )
    .await
    .unwrap();
    let second = receiver
        .append_image_correction(f.grant.secret(), &wire)
        .await
        .unwrap();
    assert_eq!(second.event_id, first.event_id);
    assert!(matches!(
        second.disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    f.operator.revoke(f.grant.grant_id()).await.unwrap();
    assert_eq!(
        receiver
            .append_image_correction(f.grant.secret(), &wire)
            .await,
        Err(HomewalkAdmissionError::AccessDenied)
    );
    let counts = f.admin.query_one("SELECT (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.entity_aliases), (SELECT count(*) FROM engram.memory_correction_audit)", &[]).await.unwrap();
    for index in 0..3 {
        assert_eq!(counts.get::<_, i64>(index), 0);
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
