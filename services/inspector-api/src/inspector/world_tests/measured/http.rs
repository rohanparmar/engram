//! Actual public HTTP consumer over the retained measurement fixture.
use super::*;
#[path = "startup.rs"]
pub(super) mod startup;
use axum::body::{to_bytes, Body};
use axum::http::Request;
use axum::response::IntoResponse;
use tower::ServiceExt;

pub(super) const CAPABILITY: &str = "measurement-inspector-capability-0123456789";

pub(super) async fn read(
    inspector: Arc<PostgresInspectorData>,
    import: Uuid,
) -> axum::response::Response {
    crate::inspector::router(
        crate::inspector::InspectorHttpState::enabled(CAPABILITY, inspector).unwrap(),
    )
    .oneshot(
        Request::builder()
            .uri(format!("/v1/homewalk/imports/{import}/measurements"))
            .header("X-Engram-Memory-Capability", CAPABILITY)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap()
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "keep the complete public response assertions with their exact admitted fixture inputs"
)]
pub(super) async fn check(
    inspector: Arc<PostgresInspectorData>,
    import: Uuid,
    measurement: &HomewalkObservationMeasurement,
    event: Uuid,
    actor: Uuid,
    wire: &[u8],
    artifacts: &[HomewalkArtifactReference; 3],
    admin: &tokio_postgres::Client,
    expected_sources: usize,
    expected_reason: Reason,
) {
    let before: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let response = read(inspector, import).await;
    let after: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        response.status(),
        200,
        "actual measurement HTTP route must consume the installed owner"
    );
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["vary"], "X-Engram-Memory-Capability");
    let bytes = to_bytes(response.into_body(), 1_048_576).await.unwrap();
    if let Some(path) = std::env::var_os("ENGRAM_TEST_MEASUREMENT_RESPONSE_FILE") {
        std::fs::write(path, &bytes).unwrap();
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let checked =
        chrono::DateTime::parse_from_rfc3339(body["checked_at"]["rfc3339"].as_str().unwrap())
            .unwrap();
    assert!(before <= checked && checked <= after);
    assert_eq!(
        body["checked_at"]["seconds"],
        checked.timestamp().to_string()
    );
    assert_eq!(
        body["checked_at"]["nanos"],
        checked.timestamp_subsec_nanos()
    );
    assert_eq!(
        body["contract_version"],
        "engram.native-measurement-explanation/draft-v1"
    );
    assert_eq!(body["import_id"], import.to_string());
    assert_eq!(body["canonical_observations_available"], false);
    assert_eq!(body["candidates"][0]["verdict"], "UNKNOWN");
    for reason in [
        expected_reason.code(),
        "NATIVE_QUALIFICATION_UNAVAILABLE",
        "MODEL_QUALIFICATION_UNAVAILABLE",
    ] {
        assert!(body["candidates"][0]["reasons"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(reason)));
    }
    assert_eq!(
        body["measurement_sources"].as_array().unwrap().len(),
        expected_sources
    );
    if expected_reason == Reason::MeasurementInputUnavailable {
        assert_eq!(body["measurement_sources"], serde_json::json!([]));
        return;
    }
    if body["measurement_sources"].as_array().unwrap().len() == 2 {
        let mut first = body["measurement_sources"][0].clone();
        let mut second = body["measurement_sources"][1].clone();
        assert_eq!(second["event_id"], id(0xb2).to_string());
        assert_ne!(first["event_wire_sha256"], second["event_wire_sha256"]);
        for value in [&mut first, &mut second] {
            value.as_object_mut().unwrap().remove("event_id");
            value.as_object_mut().unwrap().remove("event_wire_sha256");
        }
        assert_eq!(
            first, second,
            "equal measurement payloads remain distinct admitted Events"
        );
    }
    let source = &body["measurement_sources"][0];
    assert_eq!(source["event_id"], event.to_string());
    assert_eq!(source["actor_id"], actor.to_string());
    assert_eq!(
        source["event_wire_sha256"],
        crate::inspector::lower_hex(&Sha256::digest(wire))
    );
    assert_eq!(source["measured_at"]["seconds"], "1700000000");
    assert_eq!(source["measured_at"]["nanos"], 101);
    assert_eq!(
        source["clock_uncertainty_ns"],
        serde_json::json!(measurement.clock_uncertainty_ns.map(|v| v.to_string()))
    );
    assert_eq!(source["source_evidence"][0]["evidence_ref_ordinal"], 0);
    assert_eq!(
        source["candidate"]["external_candidate_id"],
        measurement
            .candidate
            .as_ref()
            .unwrap()
            .external_candidate_id
    );
    let reference = measurement.candidate.as_ref().unwrap();
    assert_eq!(
        source["candidate"],
        serde_json::json!({
            "source_session_id":reference.source_session_id,
            "source_package_sha256":crate::inspector::lower_hex(&reference.source_package_sha256),
            "imported_revision":reference.imported_revision.to_string(),
            "candidate_batch_event_id":Uuid::from_slice(&reference.candidate_batch_event_id).unwrap().to_string(),
            "candidate_batch_sha256":crate::inspector::lower_hex(&reference.candidate_batch_sha256),
            "external_candidate_id":reference.external_candidate_id,
            "candidate_sha256":crate::inspector::lower_hex(&reference.candidate_sha256)
        })
    );
    assert_eq!(
        source["source_evidence"][0]["event_id"],
        Uuid::from_slice(&measurement.source_evidence[0].event_id)
            .unwrap()
            .to_string()
    );
    assert_eq!(
        source["measurement_valid_time"]["end"],
        serde_json::Value::Null
    );
    assert_eq!(source["source_frame"], measurement.source_frame);
    if measurement.source_frame.len() == 256 {
        let source_bytes = serde_json::to_vec(source).unwrap().len();
        assert!(
            source_bytes * 240 > 1_048_576,
            "240 otherwise identical valid sources exceed the byte cap alone"
        );
    }
    assert_eq!(
        source["subject_bounds"],
        serde_json::json!({"coordinate_frame":measurement.source_frame,"min_x_m":1.0,"min_y_m":1.0,"min_z_m":1.0,"max_x_m":2.0,"max_y_m":2.0,"max_z_m":2.0})
    );
    assert_eq!(source["reference_error_bound_m"], 0.01);
    for (index, (field, installed)) in [
        ("clock_qualification", "clock"),
        ("frame_qualification", "frame"),
        ("quality_profile", "quality"),
    ]
    .iter()
    .enumerate()
    {
        let signed = [
            measurement.clock_qualification.as_ref().unwrap(),
            measurement.frame_qualification.as_ref().unwrap(),
            measurement.quality_profile.as_ref().unwrap(),
        ][index];
        assert_artifact(&source[field], signed);
        assert_artifact(
            &body["installed_measurement_artifacts"][installed],
            &artifacts[index],
        );
    }
    assert!(body.get("entity_id").is_none() && body.get("dependency_roots").is_none());
}

fn assert_artifact(actual: &serde_json::Value, expected: &HomewalkArtifactReference) {
    let artifact = expected.artifact.as_ref().unwrap();
    assert_eq!(
        *actual,
        serde_json::json!({
            "kind":engram_core::proto::HomewalkArtifactKind::try_from(expected.kind).unwrap().as_str_name(),
            "hash_profile":"HOMEWALK_HASH_PROFILE_SHA256_EXACT_BYTES",
            "artifact":{"name":artifact.name,"version":artifact.version,"content_hash":crate::inspector::lower_hex(&artifact.content_hash)}
        })
    );
}

/// Exercise the real router and owner; no encoder seam or injected report.
pub(super) async fn check_byte_refusal(inspector: Arc<PostgresInspectorData>, import: Uuid) {
    let response = read(inspector, import).await;
    assert_eq!(
        response.status(),
        413,
        "valid retained sources must hit the whole-response byte cap"
    );
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["vary"], "X-Engram-Memory-Capability");
    let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
    let actual: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let expected = crate::inspector::InspectorHttpError::from_read(
        crate::inspector::InspectorReadError::ResourceLimit,
    )
    .into_response();
    let expected = to_bytes(expected.into_body(), 4096).await.unwrap();
    assert_eq!(
        actual,
        serde_json::from_slice::<serde_json::Value>(&expected).unwrap()
    );
    assert!(actual.get("measurement_sources").is_none());
}
