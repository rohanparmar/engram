use std::time::Duration;

use ed25519_dalek::SigningKey;
use engram_core::event::evidence_object_schema_registration;
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_admission::{
    candidate_assessment_schema_registration, candidate_batch_schema_registration,
    source_schema_registrations, source_verification_schema_registration,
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

#[path = "homewalk_review_cases/mod.rs"]
mod review_cases;

#[path = "homewalk/verified_import_cases.rs"]
mod verified_import_cases;

#[path = "homewalk/reviewed_sources.rs"]
mod reviewed_source_cases;

#[path = "homewalk/human_teaching.rs"]
mod human_teaching_cases;

#[path = "homewalk/image_teaching.rs"]
mod image_teaching_cases;

#[path = "homewalk/aa9_sources.rs"]
mod aa9_sources;

#[path = "homewalk/app_sources.rs"]
mod app_sources;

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
    sign_synthetic_event(event, registration)
}

fn sign_synthetic_event(
    mut event: EventEnvelope,
    registration: engram_core::event::EventSchemaRegistration<'_>,
) -> Vec<u8> {
    let key = synthetic_key(Uuid::from_slice(&event.source_actor_id).unwrap());
    event.content_hash.clear();
    event.signature = None;
    let registrations = [registration];
    let exact_wire = event.encode_to_vec();
    let unsigned = SchemaAdmission::new(&registrations)
        .unwrap()
        .decode(&exact_wire)
        .unwrap();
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

fn synthetic_key(actor: Uuid) -> SigningKey {
    use sha2::{Digest, Sha256};
    // Deterministic PUBLIC test seed, never a credential provisioning scheme.
    // Each actor has its own key; canonical policy prohibits key sharing.
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM SYNTHETIC ADMISSION TEST KEY ONLY");
    hash.update(actor.as_bytes());
    SigningKey::from_bytes(&hash.finalize().into())
}

fn model_policy(actor: Uuid) -> SourceAdmissionPolicySnapshot {
    use std::fmt::Write as _;
    let mut event_types = source_schema_registrations()
        .iter()
        .map(|r| r.event_type)
        .collect::<Vec<_>>();
    event_types.sort_unstable();
    let mut public_key = String::new();
    for byte in synthetic_key(actor).verifying_key().as_bytes() {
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
        "allowed_event_types": event_types,
        "keys": [{"public_key": public_key, "not_before": {"seconds": 1_700_000_000_i64, "nanos": 0}, "not_after": {"seconds": 1_900_000_000_i64, "nanos": 0}, "lifecycle": "ACTIVE"}]
    }]);
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

fn signed_review(actor: Uuid) -> Vec<u8> {
    let registration = engram_core::homewalk_admission::review_schema_registration();
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/commands.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == "review" && c["name"] == "new")
        .unwrap();
    let bytes = case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: bytes,
    });
    sign_synthetic_event(event, registration)
}

fn signed_capture(actor: Uuid) -> Vec<u8> {
    let registration = evidence_object_schema_registration();
    let original =
        EventEnvelope::decode(include_bytes!("../../../tests/fixtures/golden_event.pb").as_slice())
            .unwrap();
    let mut object =
        engram_core::proto::EvidenceObject::decode(original.payload.unwrap().value.as_slice())
            .unwrap();
    object.source_actor_id = actor.as_bytes().to_vec();
    object.privacy_class = PrivacyClass::SiteInternal as i32;
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: object.encode_to_vec(),
    });
    sign_synthetic_event(event, registration)
}

fn signed_ingest_assertion(actor: Uuid, kind: &str) -> Vec<u8> {
    let registration = match kind {
        "assessment" => candidate_assessment_schema_registration(),
        "verification" => source_verification_schema_registration(),
        _ => panic!("unknown synthetic assertion kind"),
    };
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["kind"] == kind && c["name"] == "golden")
        .unwrap();
    let payload = case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: payload,
    });
    sign_synthetic_event(event, registration)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_ingest_assertions_require_exact_bridge_or_model_source() {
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
    let bridge = Uuid::now_v7();
    let human = Uuid::now_v7();
    let denied_bridge = Uuid::now_v7();
    let capture = uuid("01989abc-0000-7000-8000-000000000004");
    for (actor, role) in [
        (model, "MODEL"),
        (bridge, "SERVICE"),
        (human, "HUMAN"),
        (denied_bridge, "SERVICE"),
    ] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &actor, &role]).await.unwrap();
    }
    let policy = ingest_assertion_policy(capture, model, bridge, human, denied_bridge);
    let reopened_policy =
        SourceAdmissionPolicySnapshot::compile(policy.exact_bytes().to_vec().into_boxed_slice())
            .unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    let grants = issue_ingest_grants_and_check_role_ceiling(
        &mut store,
        model,
        bridge,
        capture,
        human,
        denied_bridge,
    )
    .await;
    let wires = [
        signed_ingest_assertion(model, "assessment"),
        signed_ingest_assertion(bridge, "verification"),
    ];
    let http =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for (wire, grant) in wires.iter().zip(&grants) {
        check_positive_http(
            &http,
            "/v1/homewalk/sources",
            CapabilityKind::Import,
            grant.secret(),
            wire,
        )
        .await;
    }
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        reopened_policy,
    )
    .await
    .unwrap();
    for (wire, grant) in wires.iter().zip(&grants) {
        assert!(matches!(
            store
                .append_source(grant.secret(), CapabilityKind::Import, wire)
                .await
                .unwrap()
                .disposition,
            EventAppendDisposition::Duplicate(_)
        ));
        assert_retained_source_wire(&admin, wire).await;
        store.revoke(grant.grant_id()).await.unwrap();
        assert_eq!(
            store
                .append_source(grant.secret(), CapabilityKind::Import, wire)
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied)
        );
    }
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.homewalk_source_admissions), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current)", &[]).await.unwrap();
    for (column, count) in [2_i64, 2, 0, 0].iter().enumerate() {
        assert_eq!(row.get::<_, i64>(column), *count);
    }
}

async fn assert_retained_source_wire(admin: &tokio_postgres::Client, wire: &[u8]) {
    let event = EventEnvelope::decode(wire).unwrap();
    let stored: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&Uuid::from_slice(&event.event_id).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, wire);
}

fn ingest_assertion_policy(
    capture: Uuid,
    model: Uuid,
    bridge: Uuid,
    human: Uuid,
    denied_bridge: Uuid,
) -> SourceAdmissionPolicySnapshot {
    let mut policy: serde_json::Value =
        serde_json::from_slice(model_policy(capture).exact_bytes()).unwrap();
    for actor in [model, bridge, human, denied_bridge] {
        let mut row: serde_json::Value =
            serde_json::from_slice(model_policy(actor).exact_bytes()).unwrap();
        if actor == denied_bridge {
            row["sources"][0]["allowed_event_types"] =
                serde_json::json!([candidate_batch_schema_registration().event_type]);
        }
        policy["sources"]
            .as_array_mut()
            .unwrap()
            .push(row["sources"][0].clone());
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&policy).unwrap().into_boxed_slice())
        .unwrap()
}

async fn issue_ingest_grants_and_check_role_ceiling(
    store: &mut HomewalkAdmissionStore<'_>,
    model: Uuid,
    bridge: Uuid,
    capture: Uuid,
    human: Uuid,
    denied_bridge: Uuid,
) -> Vec<engram_hub::homewalk::admission::IssuedCapability> {
    let mut grants = Vec::new();
    for (actor, role, kind) in [
        (model, SourceRole::Model, CapabilityKind::Import),
        (bridge, SourceRole::Bridge, CapabilityKind::Import),
        (capture, SourceRole::Capture, CapabilityKind::Import),
        (human, SourceRole::Human, CapabilityKind::Review),
    ] {
        let grant = store
            .issue(actor, role, kind, Duration::from_mins(5))
            .await
            .unwrap();
        // Each negative has its own valid actor key, source-policy permission,
        // role-correct bearer and shape-valid signature. Only the payload/role
        // ceiling differs; malformed signatures cannot mask it.
        for payload in ["assessment", "verification"] {
            if (actor == model && payload == "assessment")
                || (actor == bridge && payload == "verification")
            {
                continue;
            }
            assert_eq!(
                store
                    .append_source(
                        grant.secret(),
                        kind,
                        &signed_ingest_assertion(actor, payload)
                    )
                    .await
                    .err(),
                Some(HomewalkAdmissionError::AccessDenied)
            );
        }
        grants.push(grant);
    }
    let denied = store
        .issue(
            denied_bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(5),
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .append_source(
                denied.secret(),
                CapabilityKind::Import,
                &signed_ingest_assertion(denied_bridge, "verification")
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    grants.truncate(2);
    grants
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_capture_and_human_review_have_distinct_signed_admission() {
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
    let human = Uuid::now_v7();
    let model = Uuid::now_v7();
    let capture = uuid("01989abc-0000-7000-8000-000000000004");
    for (actor, role) in [(human, "HUMAN"), (model, "MODEL")] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &actor, &role]).await.unwrap();
    }
    let mut policy: serde_json::Value =
        serde_json::from_slice(model_policy(capture).exact_bytes()).unwrap();
    for actor in [human, model] {
        let row: serde_json::Value =
            serde_json::from_slice(model_policy(actor).exact_bytes()).unwrap();
        policy["sources"]
            .as_array_mut()
            .unwrap()
            .push(row["sources"][0].clone());
    }
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&policy).unwrap().into_boxed_slice(),
    )
    .unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    let human_grant = store
        .issue(
            human,
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let capture_grant = store
        .issue(
            capture,
            SourceRole::Capture,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let model_grant = store
        .issue(
            model,
            SourceRole::Model,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let review_wire = signed_review(human);
    let capture_wire = signed_capture(capture);
    // MODEL has a valid registered key and review-shaped signed bytes here;
    // the actor/operation ceiling, not a broken signature, must deny it.
    assert_eq!(
        store
            .append_source(
                model_grant.secret(),
                CapabilityKind::Import,
                &signed_review(model)
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let http =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    for (path, kind, grant, wire) in [
        (
            "/v1/homewalk/sources",
            CapabilityKind::Import,
            &capture_grant,
            &capture_wire,
        ),
        (
            "/v1/homewalk/reviews",
            CapabilityKind::Review,
            &human_grant,
            &review_wire,
        ),
    ] {
        check_positive_http(&http, path, kind, grant.secret(), wire).await;
    }
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.event_projection_outbox), (SELECT count(*) FROM engram.evidence_objects), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current)", &[]).await.unwrap();
    for (column, count) in [2_i64, 2, 1, 0, 0].iter().enumerate() {
        assert_eq!(row.get::<_, i64>(column), *count);
    }
}

async fn check_positive_http(
    http: &axum::Router,
    path: &str,
    kind: CapabilityKind,
    secret: &engram_hub::homewalk::admission::CapabilitySecret,
    wire: &[u8],
) {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt as _;
    for expected in ["ACCEPTED", "DUPLICATE"] {
        let request = Request::post(path)
            .header("content-type", "application/x-protobuf")
            .header(
                "x-engram-homewalk-contract",
                engram_hub::http::homewalk::SOURCE_CONTRACT,
            )
            .header(kind.header_name(), secret.expose_header())
            .body(Body::from(wire.to_vec()))
            .unwrap();
        let response = http.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let receipt: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt["disposition"], expected);
        assert!(!String::from_utf8_lossy(&bytes).contains(&secret.expose_header()));
    }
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
        let body = if header.is_none() {
            Body::new(NeverPolledBody)
        } else {
            Body::from(wire.to_vec())
        };
        let mut request = Request::post(path).header("content-type", media).header(
            "x-engram-homewalk-contract",
            "engram.homewalk-source-admission/v1",
        );
        if let Some(header) = header {
            request = request.header(CapabilityKind::Import.header_name(), header);
        }
        let response = http
            .clone()
            .oneshot(request.body(body).unwrap())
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

struct NeverPolledBody;

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_import_http_denies_model_before_polling_body() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt as _;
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
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'MODEL',ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &model]).await.unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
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
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/homewalk/imports")
                .header("x-engram-import-capability", grant.secret().expose_header())
                .header("x-engram-homewalk-contract", "engram.homewalk-import/v1")
                .header("idempotency-key", "key")
                .header("content-type", "application/x-protobuf")
                .body(Body::new(NeverPolledBody))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["content-type"], "application/x-protobuf");
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .unwrap();
    let failure = engram_core::proto::HomewalkFailure::decode(body).unwrap();
    assert_eq!(
        failure.reason,
        engram_core::proto::HomewalkFailureReason::UntrustedSource as i32
    );
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered reconnect and permanent-key contract scenario"
)]
async fn homewalk_import_keys_and_receipts_survive_reconnect_without_false_completion() {
    use engram_core::homewalk_demo::{decode_import_receipt, decode_import_request};
    use engram_core::proto::HomewalkImportPhase;
    let (database, admin, bridge) = import_fixture().await;
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let request = synthetic_import();
    let wire = request.encode_to_vec();
    let expected = decode_import_request(&wire).unwrap();
    let scope = import_scope();
    let first = store
        .reconcile_import(grant.secret(), "import-key", &wire)
        .await
        .unwrap();
    let receipt = decode_import_receipt(&first, &expected, &scope).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(receipt.accepted_event_ids.is_empty());
    assert!(receipt.verified_evidence_ids.is_empty());
    assert!(receipt.claim_ids.is_empty());
    let id = Uuid::from_slice(&receipt.import_id).unwrap();
    assert_eq!(
        store.get_import(grant.secret(), id).await.unwrap(),
        Some(first.clone())
    );
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    assert_eq!(
        reopened
            .reconcile_import(grant.secret(), "import-key", &wire)
            .await
            .unwrap(),
        first
    );
    assert_eq!(
        reopened
            .reconcile_import(grant.secret(), "different-key", &wire)
            .await
            .unwrap(),
        first
    );
    let mut changed = request.clone();
    changed.source_package_sha256[0] ^= 1;
    for key in ["import-key", "third-key"] {
        assert_eq!(
            reopened
                .reconcile_import(grant.secret(), key, &changed.encode_to_vec())
                .await
                .err(),
            Some(HomewalkAdmissionError::Conflict)
        );
    }
    changed.imported_revision -= 1;
    assert_eq!(
        reopened
            .reconcile_import(grant.secret(), "import-key", &changed.encode_to_vec())
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    for (table, count) in [
        ("homewalk_imports", 1_i64),
        ("homewalk_import_keys", 2),
        ("homewalk_import_receipts", 2),
        ("claims", 0),
        ("beliefs_current", 0),
    ] {
        let actual: i64 = admin
            .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(actual, count, "{table}");
    }
    reopened.revoke(grant.grant_id()).await.unwrap();
    assert_eq!(
        reopened.get_import(grant.secret(), id).await.err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        reopened
            .reconcile_import(grant.secret(), "fourth-key", &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

async fn import_fixture() -> (String, tokio_postgres::Client, Uuid) {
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
    let bridge = Uuid::now_v7();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'SERVICE',ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &bridge]).await.unwrap();
    (database, admin, bridge)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered real evidence verification, restart and corruption scenario"
)]
async fn homewalk_import_reopens_exact_evidence_before_retaining_verification() {
    use engram_append::append::TrustedEventScope;
    use engram_core::homewalk_demo::{decode_import_receipt, decode_import_request};
    use engram_core::proto::{EvidenceObject, EvidenceReference, HomewalkImportPhase};
    use engram_hub::evidence::{
        load_local_site_mcap_catalog, DenyAllEvidencePolicy, EvidenceAccessContext,
        LocalMcapSource, LocalSiteMcapCatalog, ReadCapability, SiteMcapCatalog,
    };
    use sha2::{Digest, Sha256};
    let (database, admin, bridge) = import_fixture().await;
    let capture = uuid("01989abc-0000-7000-8000-000000000004");
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap();
    let capture_grant = store
        .issue(
            capture,
            SourceRole::Capture,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let controller = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let fixture = include_bytes!("../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");
    let mut event = EventEnvelope::decode(signed_capture(capture).as_slice()).unwrap();
    let object_wire = &mut event.payload.as_mut().unwrap().value;
    let mut object = EvidenceObject::decode(object_wire.as_slice()).unwrap();
    object.kind = engram_core::proto::EvidenceKind::Mcap as i32;
    object.encrypted = false;
    object.key_reference.clear();
    object.byte_size = fixture.len() as u64;
    object.sha256 = Sha256::digest(fixture).to_vec();
    object.mime_type = "application/mcap".into();
    *object_wire = object.encode_to_vec();
    event.evidence_refs = vec![EvidenceReference {
        evidence_id: object.evidence_id.clone(),
        start_time: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 101,
        }),
        channel_or_topic: "/camera/front/raw".into(),
        ..EvidenceReference::default()
    }];
    let source = event.event_id.clone();
    let source_wire = sign_synthetic_event(event, evidence_object_schema_registration());
    store
        .append_source(capture_grant.secret(), CapabilityKind::Import, &source_wire)
        .await
        .unwrap();
    let mut request = synthetic_import();
    request.source_event_ids = vec![source.clone()];
    request.source_evidence[0].event_id = source;
    let wire = request.encode_to_vec();
    let expected = decode_import_request(&wire).unwrap();
    let pending = store
        .reconcile_import(controller.secret(), "mcap", &wire)
        .await
        .unwrap();
    assert!(decode_import_receipt(&pending, &expected, &import_scope())
        .unwrap()
        .verified_evidence_ids
        .is_empty());
    let root = std::env::temp_dir().join(format!("engram-homewalk-import-mcap-{}", Uuid::now_v7()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("source.mcap");
    std::fs::write(&path, fixture).unwrap();
    let manifest = root.join("catalog.json");
    let tenant = uuid("01989abc-0000-7000-8000-000000000002");
    let site = uuid("01989abc-0000-7000-8000-000000000003");
    let scope = TrustedEventScope::new(tenant, site, capture, Uuid::now_v7(), "fixture").unwrap();
    std::fs::write(&manifest, serde_json::to_vec(&serde_json::json!({
        "profile": "engram.local-evidence-catalog/v0", "rootId": "synthetic-import",
        "tenantId": tenant.to_string(), "siteId": site.to_string(), "principalId": capture.to_string(), "purpose": "fixture",
        "entries": [{"evidenceId": Uuid::from_slice(&object.evidence_id).unwrap().to_string(), "relativePath": "source.mcap", "contentSha256": format!("{:x}", Sha256::digest(fixture)), "privacyClass": "SITE_INTERNAL"}]
    })).unwrap()).unwrap();
    let limits = engram_mcap_adapter::IndexLimits {
        max_file_bytes: 65_536,
        max_record_bytes: 65_536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65_536,
        max_total_decoded_chunk_bytes: 65_536,
        max_schema_records: 16,
        max_schema_bytes: 65_536,
        max_channel_records: 16,
        max_message_records: 256,
        max_message_bytes: 65_536,
        max_metadata_records: 16,
        max_metadata_bytes: 65_536,
        max_string_bytes: 4_096,
        max_attachment_records: 16,
    };
    let catalog = std::sync::Arc::new(
        load_local_site_mcap_catalog(&database, &scope, &manifest, &root, limits.clone())
            .await
            .unwrap(),
    );
    for (tenant, site, actor, purpose) in [
        (Uuid::now_v7(), site, capture, "fixture"),
        (tenant, Uuid::now_v7(), capture, "fixture"),
        (tenant, site, Uuid::now_v7(), "fixture"),
        (tenant, site, capture, "other"),
    ] {
        let wrong_context = EvidenceAccessContext::new(
            *tenant.as_bytes(),
            *site.as_bytes(),
            *actor.as_bytes(),
            purpose,
        )
        .unwrap();
        let wrong_catalog = LocalSiteMcapCatalog::new(
            &database,
            wrong_context,
            "synthetic-import",
            &root,
            limits.clone(),
            DenyAllEvidencePolicy,
        )
        .unwrap();
        let fresh = HomewalkAdmissionStore::open_local_candidate(
            &database,
            context(),
            source_schema_registrations(),
            model_policy(capture),
        )
        .await
        .unwrap();
        assert!(matches!(
            fresh.with_mcap_catalog(std::sync::Arc::new(wrong_catalog)),
            Err(HomewalkAdmissionError::InvalidConfiguration)
        ));
    }
    store = store.with_mcap_catalog(catalog.clone()).unwrap();
    let verified = store
        .reconcile_import(controller.secret(), "mcap", &wire)
        .await
        .unwrap();
    let receipt = decode_import_receipt(&verified, &expected, &import_scope()).unwrap();
    assert_eq!(receipt.verified_evidence_ids, vec![object.evidence_id]);
    // Byte/selector verification alone is not a verified native session,
    // reviewed candidate or geometric qualification. COMPLETE stays closed.
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(receipt.claim_ids.is_empty());
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap()
    .with_mcap_catalog(catalog.clone())
    .unwrap();
    assert_eq!(
        reopened
            .reconcile_import(controller.secret(), "mcap", &wire)
            .await
            .unwrap(),
        verified
    );
    let hidden = root.join("source-unavailable.mcap");
    std::fs::rename(&path, &hidden).unwrap();
    let missing = reopened
        .reconcile_import(controller.secret(), "mcap", &wire)
        .await
        .unwrap();
    let missing = decode_import_receipt(&missing, &expected, &import_scope()).unwrap();
    assert_eq!(missing.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(missing.verified_evidence_ids.is_empty());
    assert_eq!(
        missing.failure.unwrap().reason,
        engram_core::proto::HomewalkFailureReason::MissingEvidence as i32
    );
    std::fs::rename(&hidden, &path).unwrap();
    let restored = reopened
        .reconcile_import(controller.secret(), "mcap", &wire)
        .await
        .unwrap();
    let restored = decode_import_receipt(&restored, &expected, &import_scope()).unwrap();
    assert!(!restored.verified_evidence_ids.is_empty());
    assert!(restored.failure.is_none());
    let mut wrong_selection = request.clone();
    wrong_selection.imported_revision -= 1;
    let mut absent = wrong_selection.source_evidence[0].clone();
    absent.evidence_ref_ordinal = Some(1);
    wrong_selection.source_evidence.push(absent);
    let wrong_wire = wrong_selection.encode_to_vec();
    let wrong_expected = decode_import_request(&wrong_wire).unwrap();
    let wrong = reopened
        .reconcile_import(controller.secret(), "wrong-selection", &wrong_wire)
        .await
        .unwrap();
    let wrong = decode_import_receipt(&wrong, &wrong_expected, &import_scope()).unwrap();
    assert_eq!(wrong.phase, HomewalkImportPhase::Quarantined as i32);
    assert!(wrong.verified_evidence_ids.is_empty());
    assert_eq!(
        wrong.failure.unwrap().reason,
        engram_core::proto::HomewalkFailureReason::InvalidArgument as i32
    );
    let entered = std::sync::Arc::new(tokio::sync::Notify::new());
    let release = std::sync::Arc::new(tokio::sync::Notify::new());
    let access = EvidenceAccessContext::new(
        *tenant.as_bytes(),
        *site.as_bytes(),
        *capture.as_bytes(),
        "fixture",
    )
    .unwrap();
    let paused = SiteMcapCatalog::with_source(
        &database,
        access.clone(),
        PausedMcapSource {
            inner: LocalMcapSource::new("synthetic-import", &root, limits.clone()).unwrap(),
            entered: entered.clone(),
            release: release.clone(),
        },
        ReadCapability::CatalogLocator,
        SingleEvidencePolicy {
            context: access,
            evidence: engram_evidence::EvidenceId::new(
                *Uuid::from_slice(&restored.verified_evidence_ids[0])
                    .unwrap()
                    .as_bytes(),
            ),
            locator: engram_evidence::StableLocator::Local(
                engram_evidence::LocalLocator::new("synthetic-import", "source.mcap").unwrap(),
            ),
        },
    )
    .unwrap();
    reopened = reopened
        .with_mcap_catalog(std::sync::Arc::new(paused))
        .unwrap();
    let timeout_wire = wire.clone();
    let timeout_secret = engram_hub::homewalk::admission::CapabilitySecret::from_header(
        &controller.secret().expose_header(),
    )
    .unwrap();
    let timeout_task = tokio::spawn(async move {
        let result = reopened
            .reconcile_import(&timeout_secret, "mcap", &timeout_wire)
            .await;
        (reopened, result)
    });
    tokio::time::timeout(Duration::from_secs(5), entered.notified())
        .await
        .expect("verification reached the controlled source read");
    let (mut returned, timeout) = tokio::time::timeout(Duration::from_secs(12), timeout_task)
        .await
        .expect("aggregate verifier budget returns pending")
        .unwrap();
    let timeout = decode_import_receipt(&timeout.unwrap(), &expected, &import_scope()).unwrap();
    assert_eq!(timeout.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(timeout.verified_evidence_ids.is_empty());
    let failure = timeout.failure.unwrap();
    assert_eq!(
        failure.code,
        engram_core::proto::EngramErrorCode::Retryable as i32
    );
    assert_eq!(
        failure.reason,
        engram_core::proto::HomewalkFailureReason::RuntimeUnavailable as i32
    );
    assert!(failure.retryable);

    let expiring = returned
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_secs(1),
        )
        .await
        .unwrap();
    let grant_id = expiring.grant_id();
    let counts_sql = "SELECT (SELECT count(*) FROM engram.homewalk_imports),(SELECT count(*) FROM engram.homewalk_import_keys),(SELECT count(*) FROM engram.homewalk_import_receipts)";
    let before = admin.query_one(counts_sql, &[]).await.unwrap();
    let mut expiry_request = request;
    expiry_request.source_session_id = "expires-during-catalog-io".into();
    let expiry_task = tokio::spawn(async move {
        let result = returned
            .reconcile_import(
                expiring.secret(),
                "expires-in-io",
                &expiry_request.encode_to_vec(),
            )
            .await;
        (returned, result)
    });
    tokio::time::timeout(Duration::from_secs(5), entered.notified())
        .await
        .expect("new import waits inside evidence I/O");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let expired: bool = admin.query_one("SELECT clock_timestamp() >= expires_at FROM engram.homewalk_capability_grants WHERE grant_id=$1", &[&grant_id]).await.unwrap().get(0);
            if expired { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("database clock confirms expiry before source returns");
    release.notify_one();
    let (returned, expiry) = expiry_task.await.unwrap();
    assert_eq!(expiry.err(), Some(HomewalkAdmissionError::AccessDenied));
    let after = admin.query_one(counts_sql, &[]).await.unwrap();
    for column in 0..3 {
        assert_eq!(before.get::<_, i64>(column), after.get::<_, i64>(column));
    }
    reopened = returned.with_mcap_catalog(catalog.clone()).unwrap();
    let access = EvidenceAccessContext::new(
        *tenant.as_bytes(),
        *site.as_bytes(),
        *capture.as_bytes(),
        "fixture",
    )
    .unwrap();
    let denied = LocalSiteMcapCatalog::new(
        &database,
        access,
        "synthetic-import",
        &root,
        limits,
        DenyAllEvidencePolicy,
    )
    .unwrap();
    reopened = reopened
        .with_mcap_catalog(std::sync::Arc::new(denied))
        .unwrap();
    assert_eq!(
        reopened
            .reconcile_import(controller.secret(), "mcap", &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    reopened = reopened.with_mcap_catalog(catalog).unwrap();
    let mut corrupt = fixture.to_vec();
    corrupt[32] ^= 1;
    std::fs::write(&path, corrupt).unwrap();
    let quarantined = reopened
        .reconcile_import(controller.secret(), "mcap", &wire)
        .await
        .unwrap();
    let receipt = decode_import_receipt(&quarantined, &expected, &import_scope()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::Quarantined as i32);
    assert!(receipt.verified_evidence_ids.is_empty());
    assert_eq!(
        receipt.failure.unwrap().reason,
        engram_core::proto::HomewalkFailureReason::DigestConflict as i32
    );
    let count: i64 = admin
        .query_one("SELECT count(*) FROM engram.claims", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(&manifest).unwrap();
    std::fs::remove_dir(&root).unwrap();
}

// Controlled delay only at the source-I/O port. The release path still uses
// the actual bounded LocalMcapSource, never a caller-authored verified result.
#[derive(Clone)]
struct PausedMcapSource {
    inner: engram_hub::evidence::LocalMcapSource,
    entered: std::sync::Arc<tokio::sync::Notify>,
    release: std::sync::Arc<tokio::sync::Notify>,
}

impl engram_hub::evidence::McapIndexSource for PausedMcapSource {
    async fn index(
        &self,
        locator: &engram_evidence::StableLocator,
        capability: &engram_hub::evidence::ReadCapability,
        expected: engram_hub::evidence::ExpectedMcapObject,
    ) -> Result<engram_mcap_adapter::RawMcapIndex, engram_hub::evidence::EvidenceCatalogError> {
        self.entered.notify_one();
        self.release.notified().await;
        self.inner.index(locator, capability, expected).await
    }
}

#[derive(Clone)]
struct SingleEvidencePolicy {
    context: engram_hub::evidence::EvidenceAccessContext,
    evidence: engram_evidence::EvidenceId,
    locator: engram_evidence::StableLocator,
}

impl engram_hub::evidence::EvidenceAccessPolicy for SingleEvidencePolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &engram_hub::evidence::EvidenceAccessContext,
        _: engram_hub::evidence::EvidenceOperation,
        evidence: engram_evidence::EvidenceId,
    ) -> bool {
        context == &self.context && evidence == self.evidence
    }
    fn authorize(
        &self,
        context: &engram_hub::evidence::EvidenceAccessContext,
        operation: engram_hub::evidence::EvidenceOperation,
        evidence: engram_evidence::EvidenceId,
        privacy: engram_evidence::PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence)
            && privacy == engram_evidence::PrivacyClass::SiteInternal
    }
    fn authorize_source(
        &self,
        context: &engram_hub::evidence::EvidenceAccessContext,
        operation: engram_hub::evidence::EvidenceOperation,
        evidence: engram_evidence::EvidenceId,
        locator: &engram_evidence::StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence) && locator == &self.locator
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_unattributed_exact_retry_preserves_legacy_admission() {
    use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
    let (database, admin, _) = import_fixture().await;
    let capture = uuid("01989abc-0000-7000-8000-000000000004");
    let context = SiteEventContext::new(
        uuid("01989abc-0000-7000-8000-000000000002"),
        uuid("01989abc-0000-7000-8000-000000000003"),
        capture,
        "fixture",
    )
    .unwrap();
    let wire = signed_capture(capture);
    let mut old_owner = SiteEventLedger::open_local_candidate(
        &database,
        context,
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap();
    old_owner
        .append_local_candidate_batch(&[&wire])
        .await
        .unwrap();
    drop(old_owner);
    // This is the exact post-upgrade state of a source admitted before 0031:
    // canonical Event/admission/outbox exist, producer attribution does not.
    let mut current = HomewalkAdmissionStore::open_local_candidate(
        &database,
        self::context(),
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap();
    let grant = current
        .issue(
            capture,
            SourceRole::Capture,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let retry = current
        .append_source(grant.secret(), CapabilityKind::Import, &wire)
        .await
        .unwrap();
    assert!(matches!(
        retry.disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    let counts = admin.query_one("SELECT (SELECT count(*) FROM engram.events),(SELECT count(*) FROM engram.homewalk_source_admissions),(SELECT protobuf FROM engram.event_admission_records LIMIT 1)", &[]).await.unwrap();
    assert_eq!(counts.get::<_, i64>(0), 1);
    assert_eq!(counts.get::<_, i64>(1), 0);
    assert_eq!(counts.get::<_, Vec<u8>>(2), wire);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered public HTTP success and failure contract scenario"
)]
async fn homewalk_import_http_returns_correlated_receipts_and_typed_version_failures() {
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use engram_core::homewalk_demo::{
        decode_import_receipt, decode_import_request, IMPORT_VERSION,
    };
    use engram_core::proto::{EngramErrorCode, HomewalkFailure, HomewalkFailureReason};
    use tower::ServiceExt as _;
    let (database, _, bridge) = import_fixture().await;
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(store)));
    let request = synthetic_import();
    let wire = request.encode_to_vec();
    let expected = decode_import_request(&wire).unwrap();
    let build = |method: &str, path: &str, contract: &str, body: Vec<u8>| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("x-engram-import-capability", grant.secret().expose_header())
            .header("x-engram-homewalk-contract", contract)
            .header("idempotency-key", "http-import")
            .header("content-type", "application/x-protobuf")
            .body(Body::from(body))
            .unwrap()
    };
    let response = router
        .clone()
        .oneshot(build(
            "POST",
            "/v1/homewalk/imports",
            IMPORT_VERSION,
            wire.clone(),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let receipt_wire = to_bytes(response.into_body(), 1_048_576).await.unwrap();
    let receipt = decode_import_receipt(&receipt_wire, &expected, &import_scope()).unwrap();
    let path = format!(
        "/v1/homewalk/imports/{}",
        Uuid::from_slice(&receipt.import_id).unwrap()
    );
    let response = router
        .clone()
        .oneshot(build("GET", &path, IMPORT_VERSION, Vec::new()))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 1_048_576).await.unwrap(),
        receipt_wire
    );
    let mut wrong_body = request;
    wrong_body.contract_version = "unsupported".into();
    for (method, path, header, body) in [
        ("POST", "/v1/homewalk/imports", "unsupported", wire.clone()),
        (
            "POST",
            "/v1/homewalk/imports",
            IMPORT_VERSION,
            wrong_body.encode_to_vec(),
        ),
        ("GET", path.as_str(), "unsupported", Vec::new()),
    ] {
        let response = router
            .clone()
            .oneshot(build(method, path, header, body))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(response.headers()["cache-control"], "no-store");
        let failure =
            HomewalkFailure::decode(to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
        assert_eq!(
            failure.code,
            EngramErrorCode::ProtocolVersionMismatch as i32
        );
        assert_eq!(
            failure.reason,
            HomewalkFailureReason::UnsupportedContract as i32
        );
        assert!(!failure.retryable);
    }
    let response = router
        .clone()
        .oneshot(build("GET", &path, IMPORT_VERSION, Vec::new()))
        .await
        .unwrap();
    assert_eq!(response.headers()["vary"], "X-Engram-Import-Capability");
    for (method, path) in [("POST", "/v1/homewalk/imports"), ("GET", path.as_str())] {
        let mut request = build(method, path, IMPORT_VERSION, Vec::new());
        *request.body_mut() = Body::new(PendingBody);
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["vary"], "X-Engram-Import-Capability");
        let failure =
            HomewalkFailure::decode(to_bytes(response.into_body(), 1024).await.unwrap()).unwrap();
        assert_eq!(failure.code, EngramErrorCode::Retryable as i32);
        assert_eq!(
            failure.reason,
            HomewalkFailureReason::RuntimeUnavailable as i32
        );
        assert!(failure.retryable);
    }
}

struct PendingBody;

impl http_body::Body for PendingBody {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;
    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Pending
    }
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_import_permanent_keys_cannot_escape_through_purpose() {
    let (database, admin, _) = import_fixture().await;
    let tenant = uuid("01989abc-0000-7000-8000-000000000002");
    let site = uuid("01989abc-0000-7000-8000-000000000003");
    let operator = uuid("01989abc-0000-7000-8000-000000000004");
    let bridge = Uuid::now_v7();
    // Seed a legitimately multi-purpose operator policy and SERVICE before
    // either owner opens. Never mutate immutable policies to enable the test.
    let candidate = policy();
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'SERVICE',ARRAY['fixture','other'])", &[&tenant,&site,&bridge]).await.unwrap();
    admin.execute("INSERT INTO engram.site_event_local_policy (tenant_id,site_id,policy_snapshot_sha256,policy_epoch,exact_policy,admission_scope,purpose_scope) VALUES ($1,$2,$3,$4::text::numeric,$5,'local-development-only',ARRAY['fixture','other'])", &[&tenant,&site,&&candidate.sha256()[..],&candidate.policy_epoch().to_string(),&candidate.exact_bytes()]).await.unwrap();
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let request = synthetic_import();
    let wire = request.encode_to_vec();
    let original = store
        .reconcile_import(grant.secret(), "permanent", &wire)
        .await
        .unwrap();
    let other_context = LocalHomewalkContext::new(
        tenant,
        site,
        operator,
        "other",
        "homewalk-synthetic-bridge",
        PrivacyClass::SiteInternal,
        &[],
    )
    .unwrap();
    let mut other = HomewalkAdmissionStore::open_local_candidate(
        &database,
        other_context,
        source_schema_registrations(),
        policy(),
    )
    .await
    .unwrap();
    let other_grant = other
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    // Same session/revision with a new key still conflicts across RLS purposes.
    assert_eq!(
        other
            .reconcile_import(other_grant.secret(), "new-key", &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    let mut changed = request;
    changed.imported_revision -= 1;
    // New logical revision with an existing hidden key must roll back its row.
    assert_eq!(
        other
            .reconcile_import(other_grant.secret(), "permanent", &changed.encode_to_vec())
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    assert_eq!(
        store
            .reconcile_import(grant.secret(), "permanent", &wire)
            .await
            .unwrap(),
        original
    );
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_imports),(SELECT count(*) FROM engram.homewalk_import_keys)", &[]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 1);
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "one ordered source-arrival, concurrent-resume and producer-isolation scenario"
)]
async fn homewalk_import_resume_binds_sources_to_one_producer() {
    use axum::body::{to_bytes, Body};
    use axum::http::{Request, StatusCode};
    use engram_core::homewalk_demo::{decode_import_receipt, decode_import_request};
    use tower::ServiceExt as _;
    let (database, mut admin, bridge) = import_fixture().await;
    let capture = uuid("01989abc-0000-7000-8000-000000000004");
    let policy = model_policy(capture);
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap();
    let controller = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let capture_grant = store
        .issue(
            capture,
            SourceRole::Capture,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    let source_wire = signed_capture(capture);
    let source = EventEnvelope::decode(source_wire.as_slice())
        .unwrap()
        .event_id;
    let mut request = synthetic_import();
    request.source_event_ids = vec![source.clone()];
    request.source_evidence[0].event_id.clone_from(&source);
    let wire = request.encode_to_vec();
    let expected = decode_import_request(&wire).unwrap();
    let first = store
        .reconcile_import(controller.secret(), "resume", &wire)
        .await
        .unwrap();
    store
        .append_source(capture_grant.secret(), CapabilityKind::Import, &source_wire)
        .await
        .unwrap();
    let mut peer = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        model_policy(capture),
    )
    .await
    .unwrap();
    let peer_controller = peer
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    assert_ne!(controller.grant_id(), peer_controller.grant_id());
    // Different credentials must serialize at the producer namespace, not at
    // the per-credential revocation lock. Observe contention before release.
    admin.batch_execute("CREATE FUNCTION public.pause_homewalk_import() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN PERFORM pg_advisory_xact_lock(424244::bigint); RETURN NEW; END $f$; CREATE TRIGGER pause_homewalk_import BEFORE INSERT ON engram.homewalk_import_receipts FOR EACH ROW EXECUTE FUNCTION public.pause_homewalk_import();").await.unwrap();
    let barrier = admin.transaction().await.unwrap();
    barrier
        .query_one("SELECT pg_advisory_xact_lock(424244::bigint)", &[])
        .await
        .unwrap();
    let first_wire = wire.clone();
    let left = tokio::spawn(async move {
        store
            .reconcile_import(controller.secret(), "resume", &first_wire)
            .await
    });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid=0 AND objid=424244 AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("first import holds namespace lock before receipt insert");
    let peer_wire = wire.clone();
    let right = tokio::spawn(async move {
        peer.reconcile_import(peer_controller.secret(), "alias", &peer_wire)
            .await
    });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND NOT (classid=0 AND objid=424244) AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("independent credential waits on producer lock, not receipt barrier or unique index");
    barrier.commit().await.unwrap();
    let resumed = left.await.unwrap().unwrap();
    assert_eq!(resumed, right.await.unwrap().unwrap());
    let receipt = decode_import_receipt(&resumed, &expected, &import_scope()).unwrap();
    assert_eq!(receipt.accepted_event_ids, vec![source]);
    assert!(receipt.verified_evidence_ids.is_empty());
    let old = decode_import_receipt(&first, &expected, &import_scope()).unwrap();
    assert_eq!(receipt.receipt_revision, old.receipt_revision + 1);
    let second_context = LocalHomewalkContext::new(
        uuid("01989abc-0000-7000-8000-000000000002"),
        uuid("01989abc-0000-7000-8000-000000000003"),
        capture,
        "fixture",
        "different-producer",
        PrivacyClass::SiteInternal,
        &[],
    )
    .unwrap();
    let mut other = HomewalkAdmissionStore::open_local_candidate(
        &database,
        second_context,
        source_schema_registrations(),
        policy,
    )
    .await
    .unwrap();
    let other_capture = other
        .issue(
            capture,
            SourceRole::Capture,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    assert_eq!(
        other
            .append_source(other_capture.secret(), CapabilityKind::Import, &source_wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    let other_controller = other
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    assert!(other
        .get_import(
            other_controller.secret(),
            Uuid::from_slice(&receipt.import_id).unwrap()
        )
        .await
        .unwrap()
        .is_none());
    let own = other
        .reconcile_import(other_controller.secret(), "resume", &wire)
        .await
        .unwrap();
    let own = decode_import_receipt(&own, &expected, &import_scope()).unwrap();
    assert!(own.accepted_event_ids.is_empty());
    assert_ne!(own.import_id, receipt.import_id);
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.homewalk_source_admissions",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
    let router =
        engram_hub::http::homewalk::router(std::sync::Arc::new(tokio::sync::Mutex::new(other)));
    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/homewalk/sources")
                .header("content-type", "application/x-protobuf")
                .header(
                    "x-engram-homewalk-contract",
                    engram_hub::http::homewalk::SOURCE_CONTRACT,
                )
                .header(
                    "x-engram-import-capability",
                    other_capture.secret().expose_header(),
                )
                .body(Body::from(source_wire))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert!(to_bytes(response.into_body(), 1024)
        .await
        .unwrap()
        .is_empty());
}

fn synthetic_import() -> engram_core::proto::HomewalkImportRequest {
    use engram_core::homewalk_demo::{IDENTITY_VERSION, IMPORT_VERSION};
    use engram_core::proto::{HomewalkImportRequest, HomewalkSourceSelection};
    let source = Uuid::now_v7().as_bytes().to_vec();
    HomewalkImportRequest {
        contract_version: IMPORT_VERSION.into(),
        source_session_id: "synthetic-session".into(),
        source_package_sha256: vec![1; 32],
        source_manifest_sha256: vec![2; 32],
        source_event_ids: vec![source.clone()],
        source_evidence: vec![HomewalkSourceSelection {
            event_id: source,
            evidence_ref_ordinal: Some(0),
        }],
        reviewed_candidate_batch_sha256: vec![3; 32],
        review_receipt_event_ids: vec![Uuid::now_v7().as_bytes().to_vec()],
        external_identity_mapping_version: IDENTITY_VERSION.into(),
        imported_revision: u64::MAX,
    }
}

fn import_scope() -> engram_core::proto::Scope {
    engram_core::proto::Scope {
        tenant_id: uuid("01989abc-0000-7000-8000-000000000002")
            .as_bytes()
            .to_vec(),
        site_id: uuid("01989abc-0000-7000-8000-000000000003")
            .as_bytes()
            .to_vec(),
        purpose: "fixture".into(),
        privacy_class: PrivacyClass::SiteInternal as i32,
        ..engram_core::proto::Scope::default()
    }
}

impl http_body::Body for NeverPolledBody {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;
    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        panic!("unauthorized request body must not be polled");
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
        let mut registration = candidate_batch_schema_registration();
        match mutation {
            "actor" => modified.source_actor_id = Uuid::now_v7().as_bytes().to_vec(),
            "site" => modified.site_id = Uuid::now_v7().as_bytes().to_vec(),
            "privacy" => modified.privacy_class = PrivacyClass::Public as i32,
            "schema" => {
                modified.schema_version = "unsupported".into();
                registration.schema_version = "unsupported";
            }
            "robot" => {
                modified.robot_id = uuid("01989abc-0000-7000-8000-000000000005")
                    .as_bytes()
                    .to_vec();
                modified.robot_boot_id = uuid("01989abc-0000-7000-8000-000000000006")
                    .as_bytes()
                    .to_vec();
                modified.source_sequence = Some(1);
            }
            "signature" => modified.signature = None,
            _ => unreachable!(),
        }
        let (wire, expected) = if mutation == "signature" {
            (
                modified.encode_to_vec(),
                HomewalkAdmissionError::InvalidEnvelope,
            )
        } else {
            (
                sign_synthetic_event(modified, registration),
                if mutation == "schema" {
                    HomewalkAdmissionError::InvalidEnvelope
                } else {
                    HomewalkAdmissionError::AccessDenied
                },
            )
        };
        assert_eq!(
            store
                .append_source(secret, CapabilityKind::Import, &wire)
                .await
                .err(),
            Some(expected),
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
    let digest: Vec<u8> = barrier
        .query_one(
            "SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1",
            &[&grant_id],
        )
        .await
        .unwrap()
        .get(0);
    let high = i64::from(u32::from_be_bytes(digest[..4].try_into().unwrap()));
    let low = i64::from(u32::from_be_bytes(digest[4..8].try_into().unwrap()));
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid::bigint=$1 AND objid::bigint=$2 AND NOT granted)", &[&high, &low]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("append really waits behind the revoker's token lock before releasing it");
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

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn homewalk_expiry_during_append_rolls_back_all_effects() {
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
    admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'MODEL',ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), &model]).await.unwrap();
    admin.batch_execute("CREATE FUNCTION public.pause_homewalk_outbox() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN PERFORM pg_advisory_xact_lock(424243::bigint); RETURN NEW; END $f$; CREATE TRIGGER pause_homewalk_outbox BEFORE INSERT ON engram.event_projection_outbox FOR EACH ROW EXECUTE FUNCTION public.pause_homewalk_outbox();").await.unwrap();
    let mut writer = HomewalkAdmissionStore::open_local_candidate(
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
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    let secret = CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap();
    let barrier = admin.transaction().await.unwrap();
    barrier
        .query_one("SELECT pg_advisory_xact_lock(424243::bigint)", &[])
        .await
        .unwrap();
    let wire = signed_candidate(model);
    let append_task = tokio::spawn(async move {
        writer
            .append_source(&secret, CapabilityKind::Import, &wire)
            .await
    });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid=0 AND objid=424243 AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("otherwise valid Event passed admission and reached outbox before expiry");
    let until_expired = (grant.expires_at() - chrono::Utc::now())
        .to_std()
        .unwrap_or_default()
        + Duration::from_millis(20);
    tokio::time::sleep(until_expired).await;
    barrier.commit().await.unwrap();
    assert_eq!(
        append_task.await.unwrap().err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let counts = admin.query_one("SELECT (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.event_admission_records), (SELECT count(*) FROM engram.event_projection_outbox)", &[]).await.unwrap();
    for column in 0..3 {
        assert_eq!(counts.get::<_, i64>(column), 0);
    }
}
