use super::*;
use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use engram_core::homewalk_human_teaching::human_teaching_schema_registrations;
use engram_core::proto::HomewalkHumanTeachingAssertion;
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::{HumanTeachingAdmissionStore, IssuedCapability};
use std::sync::Arc;
use tokio::sync::Mutex;
use tower::ServiceExt;

const HUMAN_PATH: &str = "/v1/homewalk/human-teaching-assertions";
const HUMAN_CONTRACT: &str = "engram.homewalk-human-teaching-admission/v1";

fn teaching_policy(actors: &[Uuid; 5]) -> SourceAdmissionPolicySnapshot {
    let base = reviewed_source_cases::reviewed_policy(actors);
    let mut body: serde_json::Value = serde_json::from_slice(base.exact_bytes()).unwrap();
    for source in body["sources"].as_array_mut().unwrap().iter_mut().take(4) {
        let types = source["allowed_event_types"].as_array_mut().unwrap();
        types.push(human_teaching_schema_registrations()[0].event_type.into());
        types.sort_unstable_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

struct Fixture {
    database: String,
    admin: tokio_postgres::Client,
    actors: [Uuid; 5],
    operator: HomewalkAdmissionStore<'static>,
    receiver: HumanTeachingAdmissionStore,
    grants: Vec<IssuedCapability>,
}

async fn fixture() -> Fixture {
    fixture_with_policy(true).await
}

async fn fixture_with_policy(include_assertion: bool) -> Fixture {
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move { connection.await.unwrap() });
    let actors = std::array::from_fn(|_| Uuid::now_v7());
    for (actor, role) in actors
        .iter()
        .zip(["ADAPTER", "MODEL", "SERVICE", "HUMAN", "SERVICE"])
    {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), actor, &role]).await.unwrap();
    }
    let mut operator = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        if include_assertion {
            teaching_policy(&actors)
        } else {
            reviewed_source_cases::reviewed_policy(&actors)
        },
    )
    .await
    .unwrap();
    let mut grants = Vec::new();
    for (actor, (role, kind)) in actors.iter().zip([
        (SourceRole::Capture, CapabilityKind::Import),
        (SourceRole::Model, CapabilityKind::Import),
        (SourceRole::Bridge, CapabilityKind::Import),
        (SourceRole::Human, CapabilityKind::Review),
        (SourceRole::Bridge, CapabilityKind::Import),
    ]) {
        grants.push(
            operator
                .issue(*actor, role, kind, Duration::from_mins(5))
                .await
                .unwrap(),
        );
    }
    let receiver = HumanTeachingAdmissionStore::open_local_candidate(
        &database,
        context(),
        if include_assertion {
            teaching_policy(&actors)
        } else {
            reviewed_source_cases::reviewed_policy(&actors)
        },
    )
    .await
    .unwrap();
    Fixture {
        database,
        admin,
        actors,
        operator,
        receiver,
        grants,
    }
}

fn assertion_event(actor: Uuid, confidence: f64) -> EventEnvelope {
    // Build a NEW assertion before signing. This never adds confidence to an old signed Event.
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/human-teaching.json"
    ))
    .unwrap();
    let teaching_bytes: Vec<u8> = corpus["original_teaching_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let mut teaching =
        engram_core::proto::HomewalkPredicateTeaching::decode(teaching_bytes.as_slice()).unwrap();
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    let scope = teaching.scope.as_mut().unwrap();
    scope.tenant_id.clone_from(&event.tenant_id);
    scope.site_id.clone_from(&event.site_id);
    scope.purpose = "fixture".into();
    scope.privacy_class = PrivacyClass::SiteInternal as i32;
    let registration = human_teaching_schema_registrations()[0];
    event.event_type = registration.event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: HomewalkHumanTeachingAssertion {
            contract_version: engram_core::homewalk_human_teaching::VERSION.into(),
            teaching: Some(teaching),
            initial_confidence: Some(confidence),
        }
        .encode_to_vec(),
    });
    event.content_hash.clear();
    event.signature = None;
    event
}

fn signed_assertion(actor: Uuid, confidence: f64) -> Vec<u8> {
    sign_synthetic_event(
        assertion_event(actor, confidence),
        human_teaching_schema_registrations()[0],
    )
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_exact_zero_is_admitted_once_and_reopens() {
    let mut f = fixture().await;
    let wire = signed_assertion(f.actors[3], 0.0);
    let event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let id = Uuid::from_slice(&event.event_id).unwrap();
    let receipt = f
        .receiver
        .append_human_teaching_assertion(f.grants[3].secret(), &wire)
        .await
        .unwrap();
    assert_eq!(receipt.event_id, Some(id));
    assert!(matches!(
        receipt.disposition,
        EventAppendDisposition::Accepted(_)
    ));
    assert!(matches!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    drop(f.receiver);
    f.receiver = HumanTeachingAdmissionStore::open_local_candidate(
        &f.database,
        context(),
        teaching_policy(&f.actors),
    )
    .await
    .unwrap();
    assert!(matches!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
    let retained: Vec<u8> = f
        .admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(retained, wire);
    let row = f.admin.query_one("SELECT (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.event_admission_records), (SELECT count(*) FROM engram.event_projection_outbox), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current), (SELECT count(*) FROM engram.homewalk_external_identities)", &[]).await.unwrap();
    for index in 0..3 {
        assert_eq!(row.get::<_, i64>(index), 1);
    }
    for index in 3..6 {
        assert_eq!(row.get::<_, i64>(index), 0);
    }
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_nested_scope_cannot_escape_receiving_context() {
    let mut f = fixture().await;
    for field in ["tenant", "site", "purpose", "privacy", "robot"] {
        let mut event = assertion_event(f.actors[3], 0.0);
        let payload = event.payload.as_mut().unwrap();
        let mut assertion =
            HomewalkHumanTeachingAssertion::decode(payload.value.as_slice()).unwrap();
        let scope = assertion.teaching.as_mut().unwrap().scope.as_mut().unwrap();
        match field {
            "tenant" => scope.tenant_id = Uuid::now_v7().as_bytes().to_vec(),
            "site" => scope.site_id = Uuid::now_v7().as_bytes().to_vec(),
            "purpose" => scope.purpose = "different-purpose".into(),
            "privacy" => scope.privacy_class = PrivacyClass::Public as i32,
            "robot" => scope.robot_id = Uuid::now_v7().as_bytes().to_vec(),
            _ => unreachable!(),
        }
        payload.value = assertion.encode_to_vec();
        let wire = sign_synthetic_event(event, human_teaching_schema_registrations()[0]);
        assert_eq!(
            f.receiver
                .append_human_teaching_assertion(f.grants[3].secret(), &wire)
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied),
            "{field}"
        );
    }
    let count: i64 = f
        .admin
        .query_one("SELECT count(*) FROM engram.events", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
}

fn post_assertion(secret: &str, body: Body) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(HUMAN_PATH)
        .header("x-engram-review-capability", secret)
        .header("x-engram-homewalk-contract", HUMAN_CONTRACT)
        .header("content-type", "application/x-protobuf")
        .body(body)
        .unwrap()
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_http_is_explicit_and_preserves_old_routes() {
    let f = fixture().await;
    let wire = signed_assertion(f.actors[3], -0.0);
    let secret = f.grants[3].secret().expose_header();
    let legacy = engram_hub::http::homewalk::router(Arc::new(Mutex::new(f.operator)));
    assert_eq!(
        legacy
            .clone()
            .oneshot(post_assertion(&secret, Body::new(NeverPolledBody)))
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    for (path, contract) in [
        (
            "/v1/homewalk/reviews",
            "engram.homewalk-source-admission/v1",
        ),
        (
            "/v2/homewalk/reviews",
            "engram.homewalk-source-admission/v2",
        ),
    ] {
        let mut request = post_assertion(&secret, Body::from(wire.clone()));
        *request.uri_mut() = path.parse().unwrap();
        request
            .headers_mut()
            .insert("x-engram-homewalk-contract", contract.parse().unwrap());
        assert_eq!(
            legacy.clone().oneshot(request).await.unwrap().status(),
            StatusCode::BAD_REQUEST
        );
    }
    let app = legacy.merge(engram_hub::http::homewalk::human_teaching_router(Arc::new(
        Mutex::new(f.receiver),
    )));
    for disposition in ["ACCEPTED", "DUPLICATE"] {
        let response = app
            .clone()
            .oneshot(post_assertion(&secret, Body::from(wire.clone())))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        assert!(!String::from_utf8_lossy(&body).contains(&secret));
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["contractVersion"], HUMAN_CONTRACT);
        assert_eq!(body["disposition"], disposition);
        assert_eq!(body["admissionScope"], "local-development-only");
    }
    let event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let id = Uuid::from_slice(&event.event_id).unwrap();
    let retained: Vec<u8> = f
        .admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(retained, wire);
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_changed_event_identity_is_a_conflict() {
    let mut f = fixture().await;
    let wire = signed_assertion(f.actors[3], 0.0);
    f.receiver
        .append_human_teaching_assertion(f.grants[3].secret(), &wire)
        .await
        .unwrap();
    let mut event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let payload = event.payload.as_mut().unwrap();
    let mut assertion = HomewalkHumanTeachingAssertion::decode(payload.value.as_slice()).unwrap();
    assertion.initial_confidence = Some(0.5);
    payload.value = assertion.encode_to_vec();
    let changed = sign_synthetic_event(event, human_teaching_schema_registrations()[0]);
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &changed)
            .await
            .err(),
        Some(HomewalkAdmissionError::Conflict)
    );
    assert!(matches!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Duplicate(_)
    ));
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_http_authorizes_before_body_and_rechecks_after_body() {
    let mut f = fixture().await;
    let wire = signed_assertion(f.actors[3], 0.0);
    let secret = f.grants[3].secret().expose_header();
    let app = engram_hub::http::homewalk::human_teaching_router(Arc::new(Mutex::new(f.receiver)));
    for index in [0, 1, 2, 4] {
        let request = post_assertion(
            &f.grants[index].secret().expose_header(),
            Body::new(NeverPolledBody),
        );
        assert_eq!(
            app.clone().oneshot(request).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_headers_before_body(&app, &secret).await;
    let mut missing = post_assertion(&secret, Body::new(NeverPolledBody));
    missing.headers_mut().remove("x-engram-review-capability");
    assert_eq!(
        app.clone().oneshot(missing).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let mut query = post_assertion(&secret, Body::new(NeverPolledBody));
    *query.uri_mut() = format!("{HUMAN_PATH}?token=not-a-credential")
        .parse()
        .unwrap();
    assert_eq!(
        app.clone().oneshot(query).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );

    let (sent, received) = tokio::sync::mpsc::channel(1);
    let body =
        http_body_util::StreamBody::new(tokio_stream::wrappers::ReceiverStream::new(received));
    let response = tokio::spawn(
        app.clone()
            .oneshot(post_assertion(&secret, Body::new(body))),
    );
    sent.send(Ok::<_, std::convert::Infallible>(http_body::Frame::data(
        axum::body::Bytes::new(),
    )))
    .await
    .unwrap();
    let capacity = tokio::time::timeout(Duration::from_secs(5), sent.reserve())
        .await
        .unwrap()
        .unwrap();
    // Capacity proves the initial authorized request reached body polling.
    f.operator.revoke(f.grants[3].grant_id()).await.unwrap();
    capacity.send(Ok(http_body::Frame::data(axum::body::Bytes::from(wire))));
    drop(sent);
    assert_eq!(
        response.await.unwrap().unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.oneshot(post_assertion(&secret, Body::new(NeverPolledBody)))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        f.admin
            .query_one("SELECT count(*) FROM engram.events", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

async fn assert_headers_before_body(app: &axum::Router, secret: &str) {
    for (header, value, expected) in [
        ("x-engram-review-capability", "bad", StatusCode::FORBIDDEN),
        (
            "x-engram-homewalk-contract",
            "future",
            StatusCode::BAD_REQUEST,
        ),
        (
            "content-type",
            "application/json",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            "content-encoding",
            "gzip",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
    ] {
        let mut request = post_assertion(secret, Body::new(NeverPolledBody));
        request.headers_mut().insert(header, value.parse().unwrap());
        assert_eq!(
            app.clone().oneshot(request).await.unwrap().status(),
            expected
        );
    }
    for header in [
        "x-engram-review-capability",
        "x-engram-homewalk-contract",
        "content-type",
    ] {
        let mut request = post_assertion(secret, Body::new(NeverPolledBody));
        let value = request.headers()[header].clone();
        request.headers_mut().append(header, value);
        let expected = if header == "x-engram-review-capability" {
            StatusCode::FORBIDDEN
        } else if header == "content-type" {
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(
            app.clone().oneshot(request).await.unwrap().status(),
            expected
        );
    }
}

fn assertion_with_wrong_key(actor: Uuid, key_actor: Uuid) -> Vec<u8> {
    let event = assertion_event(actor, 0.0).encode_to_vec();
    let unsigned = SchemaAdmission::new(human_teaching_schema_registrations())
        .unwrap()
        .decode(&event)
        .unwrap();
    let wrong_key = synthetic_key(key_actor);
    sign(
        &unsigned,
        &SigningKeyRecord::new(
            &wrong_key,
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_rejects_roles_keys_source_spoofing_and_revoked_retry() {
    let mut f = fixture().await;
    let wire = signed_assertion(f.actors[3], 0.0);
    for index in [0, 1, 2, 4] {
        assert_eq!(
            f.receiver
                .append_human_teaching_assertion(
                    f.grants[index].secret(),
                    &signed_assertion(f.actors[index], 0.0)
                )
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied)
        );
        assert_eq!(
            f.operator
                .issue(
                    f.actors[index],
                    SourceRole::Human,
                    CapabilityKind::Review,
                    Duration::from_mins(1)
                )
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied)
        );
    }
    let human_import = f
        .operator
        .issue(
            f.actors[3],
            SourceRole::Human,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(human_import.secret(), &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(
                f.grants[3].secret(),
                &signed_assertion(f.actors[1], 0.0)
            )
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let wrong_key_wire = assertion_with_wrong_key(f.actors[3], f.actors[1]);
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wrong_key_wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    for field in ["tenant", "site", "privacy", "robot"] {
        let mut event = assertion_event(f.actors[3], 0.0);
        match field {
            "tenant" => event.tenant_id = Uuid::now_v7().as_bytes().to_vec(),
            "site" => event.site_id = Uuid::now_v7().as_bytes().to_vec(),
            "privacy" => event.privacy_class = PrivacyClass::Public as i32,
            "robot" => {
                event.robot_id = Uuid::now_v7().as_bytes().to_vec();
                event.robot_boot_id = Uuid::now_v7().as_bytes().to_vec();
                event.source_sequence = Some(1);
            }
            _ => unreachable!(),
        }
        let changed = sign_synthetic_event(event, human_teaching_schema_registrations()[0]);
        assert_eq!(
            f.receiver
                .append_human_teaching_assertion(f.grants[3].secret(), &changed)
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied),
            "{field}"
        );
    }
    f.receiver
        .append_human_teaching_assertion(f.grants[3].secret(), &wire)
        .await
        .unwrap();
    f.operator.revoke(f.grants[3].grant_id()).await.unwrap();
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_signed_malformed_payloads_do_not_append() {
    let mut f = fixture().await;
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/human-teaching.json"
    ))
    .unwrap();
    let mut count = 0;
    for case in corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case.get("error").is_some())
    {
        let payload: Vec<u8> = case["wire_hex"]
            .as_str()
            .unwrap()
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let mut event = assertion_event(f.actors[3], 0.0);
        event.payload.as_mut().unwrap().value = payload;
        let mut signing_registration = human_teaching_schema_registrations()[0];
        // The hostile producer signs malformed payload bytes; only the receiver
        // uses the real closed payload validator. Outer Event/signature stay real.
        signing_registration.validator = |_, _| Ok(());
        let wire = sign_synthetic_event(event, signing_registration);
        assert_eq!(
            f.receiver
                .append_human_teaching_assertion(f.grants[3].secret(), &wire)
                .await
                .err(),
            Some(HomewalkAdmissionError::InvalidEnvelope),
            "{}",
            case["name"]
        );
        count += 1;
    }
    assert_eq!(count, 30);
    assert_eq!(
        f.admin
            .query_one("SELECT count(*) FROM engram.events", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_does_not_upgrade_installed_policy_or_old_teaching() {
    let mut f = fixture_with_policy(false).await;
    let wire = signed_assertion(f.actors[3], 0.0);
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &wire)
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    assert_eq!(
        HumanTeachingAdmissionStore::open_local_candidate(
            &f.database,
            context(),
            teaching_policy(&f.actors)
        )
        .await
        .err(),
        Some(HomewalkAdmissionError::InvalidConfiguration)
    );
    let retained: Vec<u8> = f
        .admin
        .query_one(
            "SELECT exact_policy FROM engram.site_event_local_policy",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        retained,
        reviewed_source_cases::reviewed_policy(&f.actors).exact_bytes()
    );
    let original = reviewed_source_cases::signed_review_input(f.actors[3], 2);
    assert_eq!(
        f.receiver
            .append_human_teaching_assertion(f.grants[3].secret(), &original)
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    assert!(matches!(
        f.operator
            .append_reviewed_source(f.grants[3].secret(), CapabilityKind::Review, &original)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
    assert_eq!(
        f.admin
            .query_one("SELECT count(*) FROM engram.events", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_expiry_at_final_write_rolls_back_every_effect() {
    let mut f = fixture().await;
    f.admin.batch_execute("CREATE FUNCTION public.pause_human_outbox() RETURNS trigger LANGUAGE plpgsql AS $f$ BEGIN PERFORM pg_advisory_xact_lock(424245::bigint); RETURN NEW; END $f$; CREATE TRIGGER pause_human_outbox BEFORE INSERT ON engram.event_projection_outbox FOR EACH ROW EXECUTE FUNCTION public.pause_human_outbox();").await.unwrap();
    let grant = f
        .operator
        .issue(
            f.actors[3],
            SourceRole::Human,
            CapabilityKind::Review,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
    let secret = engram_hub::homewalk::admission::CapabilitySecret::from_header(
        &grant.secret().expose_header(),
    )
    .unwrap();
    let wire = signed_assertion(f.actors[3], 0.0);
    let barrier = f.admin.transaction().await.unwrap();
    barrier
        .query_one("SELECT pg_advisory_xact_lock(424245::bigint)", &[])
        .await
        .unwrap();
    let append = tokio::spawn(async move {
        f.receiver
            .append_human_teaching_assertion(&secret, &wire)
            .await
    });
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: bool = barrier.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND classid=0 AND objid=424245 AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("real HUMAN Event reached blocked outbox before expiry");
    // Wait against the server clock, not a caller timestamp or timing-only race.
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let expired: bool = barrier.query_one("SELECT clock_timestamp()>expires_at FROM engram.homewalk_capability_grants WHERE grant_id=$1", &[&grant.grant_id()]).await.unwrap().get(0);
            if expired { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    barrier.commit().await.unwrap();
    assert_eq!(
        append.await.unwrap().err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let row = f.admin.query_one("SELECT (SELECT count(*) FROM engram.events), (SELECT count(*) FROM engram.event_admission_records), (SELECT count(*) FROM engram.event_projection_outbox), (SELECT count(*) FROM engram.homewalk_source_admissions)", &[]).await.unwrap();
    for index in 0..4 {
        assert_eq!(row.get::<_, i64>(index), 0);
    }
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL admission harness"]
async fn human_teaching_http_bounds_body_deadline_and_conflicts() {
    let f = fixture().await;
    let wire = signed_assertion(f.actors[3], 0.0);
    let secret = f.grants[3].secret().expose_header();
    let app = engram_hub::http::homewalk::human_teaching_router(Arc::new(Mutex::new(f.receiver)));
    for (body, expected) in [
        (
            Body::from(vec![0; engram_core::event::MAX_EVENT_ENVELOPE_BYTES + 1]),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (Body::from("not a protobuf"), StatusCode::BAD_REQUEST),
        (Body::new(PendingBody), StatusCode::REQUEST_TIMEOUT),
    ] {
        let response = app
            .clone()
            .oneshot(post_assertion(&secret, body))
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        assert_eq!(response.headers()["cache-control"], "no-store");
    }
    assert_eq!(
        app.clone()
            .oneshot(post_assertion(&secret, Body::from(wire.clone())))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let mut event = EventEnvelope::decode(wire.as_slice()).unwrap();
    let payload = event.payload.as_mut().unwrap();
    let mut assertion = HomewalkHumanTeachingAssertion::decode(payload.value.as_slice()).unwrap();
    assertion.initial_confidence = Some(0.5);
    payload.value = assertion.encode_to_vec();
    let changed = sign_synthetic_event(event, human_teaching_schema_registrations()[0]);
    assert_eq!(
        app.clone()
            .oneshot(post_assertion(&secret, Body::from(changed)))
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        app.oneshot(post_assertion(&secret, Body::from(wire)))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
}
