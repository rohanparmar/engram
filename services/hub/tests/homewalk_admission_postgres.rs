use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::event::evidence_object_schema_registration;
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_admission::{
    candidate_batch_schema_registration, source_schema_registrations,
};
use engram_core::proto::{homewalk_operation, EventEnvelope, HomewalkOperation, PrivacyClass};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::homewalk::admission::{
    CapabilityKind, HomewalkAdmissionError, HomewalkAdmissionStore, LocalHomewalkContext,
    SourceRole,
};
use prost::Message;
use tokio_postgres::NoTls;
use uuid::Uuid;

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

fn candidate_payload() -> Vec<u8> {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/operations.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "candidate_batch")
        .unwrap();
    let bytes: Vec<_> = case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let Some(homewalk_operation::Body::CandidateBatch(batch)) =
        HomewalkOperation::decode(bytes.as_slice()).unwrap().body
    else {
        panic!("candidate fixture");
    };
    batch.encode_to_vec()
}

fn signed_candidate(actor: Uuid) -> Vec<u8> {
    let registration = candidate_batch_schema_registration();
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
        value: candidate_payload(),
    });
    let registrations = [registration];
    let exact_wire = event.encode_to_vec();
    let unsigned = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&exact_wire)
        .unwrap();
    let key = SigningKey::from_bytes(&[0x61; 32]); // Synthetic test key, never deployment credentials.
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

fn model_policy(actor: Uuid) -> SourceAdmissionPolicySnapshot {
    use std::fmt::Write as _;
    let mut public_key = String::new();
    for byte in SigningKey::from_bytes(&[0x61; 32])
        .verifying_key()
        .as_bytes()
    {
        write!(&mut public_key, "{byte:02x}").unwrap();
    }
    let mut body: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    body["sources"] = serde_json::json!([{
        "tenant_id": "01989abc000070008000000000000002",
        "site_id": "01989abc000070008000000000000003",
        "source_actor_id": actor.simple().to_string(),
        "allowed_event_types": [candidate_batch_schema_registration().event_type],
        "keys": [{"public_key": public_key, "not_before": {"seconds": 1_700_000_000_i64, "nanos": 0}, "not_after": {"seconds": 1_900_000_000_i64, "nanos": 0}, "lifecycle": "ACTIVE"}]
    }]);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_signed_sources_bind_current_grant_role_scope_and_exact_wire() {
    use engram_hub::events::EventAppendDisposition;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    let model = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'MODEL',ARRAY['fixture'])",
        &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &model]).await.unwrap();
    let registry = source_schema_registrations();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        registry,
        model_policy(model),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            model,
            SourceRole::Model,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let wire = signed_candidate(model);
    let first = store
        .append_source(grant.secret(), CapabilityKind::Import, &wire)
        .await
        .unwrap();
    assert!(matches!(
        first.disposition,
        EventAppendDisposition::Accepted(_)
    ));
    assert!(matches!(
        store
            .append_source(grant.secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    let event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let stored: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&Uuid::from_slice(&event.event_id).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, wire);
    check_source_http(store, &wire, grant.secret()).await;
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        registry,
        model_policy(model),
    )
    .await
    .unwrap();
    check_denied_sources(&mut store, model, grant.secret()).await;
    store.revoke(grant.grant_id()).await.unwrap();
    assert_eq!(
        store
            .append_source(grant.secret(), CapabilityKind::Import, &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let count: i64 = admin
        .query_one("SELECT count(*) FROM engram.events", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
}

async fn check_source_http(
    store: HomewalkAdmissionStore<'static>,
    wire: &[u8],
    secret: &engram_hub::homewalk::admission::CapabilitySecret,
) {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt as _;
    // Actual Router boundary: unsupported/malformed bodies are not interpreted
    // or disclosed until the current durable bearer has been checked.
    let http =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for (header, path, media, expected) in [
        (None, "/v1/homewalk/sources", "wrong", StatusCode::FORBIDDEN),
        (
            Some(secret.expose_header()),
            "/v1/homewalk/sources?token=not-allowed",
            "application/x-protobuf",
            StatusCode::BAD_REQUEST,
        ),
        (
            Some(secret.expose_header()),
            "/v1/homewalk/sources",
            "wrong",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            Some(secret.expose_header()),
            "/v1/homewalk/sources",
            "application/x-protobuf",
            StatusCode::OK,
        ),
    ] {
        let mut request = Request::post(path).header("content-type", media).header(
            "x-engram-homewalk-contract",
            "engram.homewalk-source-admission/v1",
        );
        if let Some(header) = header {
            request = request.header(CapabilityKind::Import.header_name(), header);
        }
        let response = http
            .clone()
            .oneshot(request.body(Body::from(wire.to_vec())).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let response_body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        assert!(!String::from_utf8_lossy(&response_body).contains(&secret.expose_header()));
    }
}

async fn check_denied_sources(
    store: &mut HomewalkAdmissionStore<'_>,
    model: Uuid,
    secret: &engram_hub::homewalk::admission::CapabilitySecret,
) {
    assert_eq!(
        store
            .append_source(secret, CapabilityKind::Review, b"invalid private body")
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    for mutation in ["actor", "site", "privacy", "schema", "robot", "signature"] {
        let mut modified = EventEnvelope::decode(signed_candidate(model).as_slice()).unwrap();
        match mutation {
            "actor" => modified.source_actor_id = Uuid::now_v7().as_bytes().to_vec(),
            "site" => modified.site_id = Uuid::now_v7().as_bytes().to_vec(),
            "privacy" => modified.privacy_class = PrivacyClass::Public as i32,
            "schema" => modified.schema_version = "unsupported".into(),
            "robot" => {
                modified.robot_id = uuid("01989abc-0000-7000-8000-000000000005")
                    .as_bytes()
                    .to_vec();
            }
            "signature" => modified.signature = None,
            _ => unreachable!(),
        }
        assert!(
            store
                .append_source(secret, CapabilityKind::Import, &modified.encode_to_vec())
                .await
                .is_err(),
            "{mutation}"
        );
    }
}

fn context() -> LocalHomewalkContext {
    LocalHomewalkContext::new(
        uuid("01989abc-0000-7000-8000-000000000002"),
        uuid("01989abc-0000-7000-8000-000000000003"),
        uuid("01989abc-0000-7000-8000-000000000004"),
        "fixture",
        "homewalk-synthetic-bridge",
        PrivacyClass::SiteInternal,
        &[],
    )
    .unwrap()
}

fn policy() -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(
        include_bytes!("../../../config/event-source-admission/draft-m1-002-source-profile.json")
            .to_vec()
            .into_boxed_slice(),
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_capabilities_are_scoped_durable_expiring_and_revocable() {
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let admin_url = std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(&admin_url, NoTls).await.unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    let human = Uuid::now_v7();
    let model = Uuid::now_v7();
    for (actor, role) in [(human, "HUMAN"), (model, "MODEL")] {
        admin.execute("INSERT INTO engram.actors (tenant_id, site_id, actor_id, actor_type, purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &actor, &role]).await.unwrap();
    }
    let registry = [evidence_object_schema_registration()];
    let mut store =
        HomewalkAdmissionStore::open_local_candidate(&database, context(), &registry, policy())
            .await
            .unwrap();
    assert_eq!(
        store
            .issue(
                model,
                SourceRole::Human,
                CapabilityKind::Review,
                Duration::from_mins(1)
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        store
            .issue(
                model,
                SourceRole::Model,
                CapabilityKind::Review,
                Duration::from_mins(1)
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let issued = store
        .issue(
            human,
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    check_grant_scope(&database, issued.secret()).await;
    check_issuance_bounds(&mut store, human).await;
    assert!(store
        .authorize(issued.secret(), CapabilityKind::Review)
        .await
        .is_ok());
    assert_eq!(
        store
            .authorize(issued.secret(), CapabilityKind::Import)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    drop(store);
    let mut store =
        HomewalkAdmissionStore::open_local_candidate(&database, context(), &registry, policy())
            .await
            .unwrap();
    assert!(store
        .authorize(issued.secret(), CapabilityKind::Review)
        .await
        .is_ok());
    store.revoke(issued.grant_id()).await.unwrap();
    store.revoke(issued.grant_id()).await.unwrap();
    assert_eq!(
        store
            .authorize(issued.secret(), CapabilityKind::Review)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let expiring = store
        .issue(
            human,
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_millis(10),
        )
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(
        store
            .authorize(expiring.secret(), CapabilityKind::Review)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

async fn check_issuance_bounds(store: &mut HomewalkAdmissionStore<'_>, human: Uuid) {
    for ttl in [
        Duration::ZERO,
        Duration::from_nanos(1),
        Duration::from_hours(24) + Duration::from_millis(1),
    ] {
        assert_eq!(
            store
                .issue(human, SourceRole::Human, CapabilityKind::Review, ttl)
                .await
                .err(),
            Some(HomewalkAdmissionError::InvalidConfiguration)
        );
    }
    assert!(store
        .issue(
            human,
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_hours(24)
        )
        .await
        .is_ok());
    assert_eq!(
        store
            .issue(
                uuid("01989abc-0000-7000-8000-000000000005"),
                SourceRole::Simulator,
                CapabilityKind::Import,
                Duration::from_mins(1)
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

async fn check_grant_scope(
    database: &str,
    secret: &engram_hub::homewalk::admission::CapabilitySecret,
) {
    let registry = [evidence_object_schema_registration()];
    for dimension in [
        "tenant", "site", "operator", "purpose", "producer", "privacy", "robot",
    ] {
        let mut tenant = uuid("01989abc-0000-7000-8000-000000000002");
        let mut site = uuid("01989abc-0000-7000-8000-000000000003");
        let mut operator = uuid("01989abc-0000-7000-8000-000000000004");
        let mut purpose = "fixture";
        let mut producer = "homewalk-synthetic-bridge";
        let mut privacy = PrivacyClass::SiteInternal;
        let mut robots = Vec::new();
        match dimension {
            "tenant" => tenant = Uuid::now_v7(),
            "site" => site = Uuid::now_v7(),
            "operator" => operator = Uuid::now_v7(),
            "purpose" => purpose = "different-purpose",
            "producer" => producer = "different-producer",
            "privacy" => privacy = PrivacyClass::Public,
            "robot" => robots.push(Uuid::now_v7()),
            _ => unreachable!(),
        }
        let context =
            LocalHomewalkContext::new(tenant, site, operator, purpose, producer, privacy, &robots)
                .unwrap();
        // A differently scoped local policy may itself be unavailable under RLS.
        // Neither a failed open nor a valid differently pinned composition can
        // reuse the original scoped grant.
        if let Ok(mut other) =
            HomewalkAdmissionStore::open_local_candidate(database, context, &registry, policy())
                .await
        {
            assert_eq!(
                other.authorize(secret, CapabilityKind::Review).await.err(),
                Some(HomewalkAdmissionError::AccessDenied),
                "{dimension}"
            );
        }
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_revocation_serializes_before_concurrent_signed_append() {
    use engram_hub::homewalk::admission::CapabilitySecret;
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (mut admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    let model = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'MODEL',ARRAY['fixture'])",
        &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &model]).await.unwrap();
    let mut writer = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(model),
    )
    .await
    .unwrap();
    let mut revoker = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(model),
    )
    .await
    .unwrap();
    let grant = writer
        .issue(
            model,
            SourceRole::Model,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let grant_id = grant.grant_id();
    // A test-only trigger pauses revocation AFTER its operational token lock is
    // acquired, so append must wait for committed revocation before interpreting
    // its otherwise valid signed Event. No timing-only race assumption.
    admin.batch_execute("CREATE FUNCTION public.pause_homewalk_revocation() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN PERFORM pg_advisory_xact_lock(424242::bigint); RETURN NEW; END $f$;
        CREATE TRIGGER pause_homewalk_revocation BEFORE INSERT ON engram.homewalk_capability_revocations FOR EACH ROW EXECUTE FUNCTION public.pause_homewalk_revocation();").await.unwrap();
    let barrier = admin.transaction().await.unwrap();
    barrier
        .query_one("SELECT pg_advisory_xact_lock(424242::bigint)", &[])
        .await
        .unwrap();
    let revoke_task = tokio::spawn(async move { revoker.revoke(grant_id).await });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid=0 AND objid=424242 AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("revocation holds token lock and waits at the test barrier");
    let wire = signed_candidate(model);
    let append_task = tokio::spawn(async move {
        writer
            .append_source(&secret, CapabilityKind::Import, &wire)
            .await
    });
    barrier.commit().await.unwrap();
    revoke_task.await.unwrap().unwrap();
    assert_eq!(
        append_task.await.unwrap().err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let count: i64 = admin
        .query_one("SELECT count(*) FROM engram.events", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
}
