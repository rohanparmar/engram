use super::*;
use engram_core::homewalk_admission::aa9_source_verification_schema_registrations;
use engram_core::proto::HomewalkSourceVerification;

const PATH: &str = "/v1/homewalk/source-verifications/aa9aad6";
const CONTRACT: &str = "engram.homewalk-aa9-source-admission/v1";

async fn append(process: &Process, secret: &str, wire: &[u8]) -> Value {
    let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let request = Request::post(format!("http://{}{PATH}", process.address))
        .header("x-engram-import-capability", secret)
        .header("x-engram-homewalk-contract", CONTRACT)
        .header("content-type", "application/x-protobuf")
        .body(Body::from(wire.to_vec()))
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        let response = client.request(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        serde_json::from_slice(
            &to_bytes(Body::new(response.into_body()), 4096)
                .await
                .unwrap(),
        )
        .unwrap()
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured binary against disposable PostgreSQL"]
async fn aa9_source_route_requires_its_explicit_receiving_profile() {
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let mut configuration = StartupFiles::new(&all, &prepared).await;
    let original = configuration.receiving();
    let mut previous = Process::start(configuration.command());
    assert_eq!(
        previous.unauthenticated_post(PATH).await,
        StatusCode::NOT_FOUND
    );
    configuration.assert_redacted(&previous.stop());

    let selected = json!({
        "contract_version":"engram.local-homewalk-receiving/v2",
        "human_teaching_assertions":false,
        "aa9_source_verification":true
    });
    configuration.set_receiving(&selected);
    let mut assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v2".into();
    assertion.native_profile = "homewalk-aa9aad6-native-verification/v1".into();
    let event_id = Uuid::now_v7();
    let wire = fixture::signed(
        &all,
        fixture::id(&all["source_actors"]["bridge"]),
        event_id.as_bytes(),
        aa9_source_verification_schema_registrations()[0],
        assertion.encode_to_vec(),
        vec![],
    );
    for disposition in ["ACCEPTED", "DUPLICATE"] {
        let mut current = Process::start(configuration.command());
        assert_eq!(
            current.unauthenticated_post(PATH).await,
            StatusCode::FORBIDDEN
        );
        let receipt = append(
            &current,
            &prepared.grants[2].secret().expose_header(),
            &wire,
        )
        .await;
        assert_eq!(
            receipt,
            json!({
                "contractVersion": CONTRACT, "eventId": event_id.to_string(),
                "disposition": disposition, "admissionScope": "local-development-only"
            })
        );
        configuration.assert_redacted(&current.stop());
    }

    let mut widened_original = original;
    widened_original["aa9_source_verification"] = json!(false);
    let mut missing = selected.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("aa9_source_verification");
    let mut empty = selected.clone();
    empty["aa9_source_verification"] = json!(false);
    let mut unknown = selected;
    unknown["implicit_source_upgrade"] = json!(true);
    for refused in [widened_original, missing, empty, unknown] {
        configuration.set_receiving(&refused);
        configuration.assert_rejected(configuration.command());
    }
}
