//! Source-only reads retain selected original MCAP messages without MODEL inputs.
use super::*;
use engram_core::proto::{
    HomewalkSourceImportPhase, HomewalkSourceImportReceipt, HomewalkSourceImportRequest,
};
use engram_hub::homewalk::admission::{CapabilityKind, NativeEvidenceSelection, SourceRole};

#[path = "source_evidence/authorization.rs"]
mod authorization;
#[path = "source_evidence/lifecycle.rs"]
mod lifecycle;

struct Admitted {
    run: Run,
    memory: IssuedCapability,
    evidence: IssuedCapability,
    selection: NativeEvidenceSelection,
    receipt: HomewalkSourceImportReceipt,
    wire: Vec<u8>,
}

async fn admitted() -> Admitted {
    let mut run = prepare_inputs(selector(), fixture::limits(), true).await;
    let wire = run
        .store
        .reconcile_source_import(
            run.grants[2].secret(),
            "source-evidence",
            &run.wire,
            &mut run.owner,
        )
        .await
        .unwrap();
    let receipt = HomewalkSourceImportReceipt::decode(wire.as_slice()).unwrap();
    assert_eq!(
        receipt.phase,
        HomewalkSourceImportPhase::SourceVerified as i32
    );
    let request = HomewalkSourceImportRequest::decode(run.wire.as_slice()).unwrap();
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let event = Uuid::from_slice(&request.source_evidence[0].event_id).unwrap();
    let subject = fixture::id(&run.all["source_actors"]["bridge"]);
    let memory = run
        .store
        .issue(
            subject,
            SourceRole::Bridge,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let evidence = run
        .store
        .issue(
            subject,
            SourceRole::Bridge,
            CapabilityKind::EvidenceRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    Admitted {
        run,
        memory,
        evidence,
        selection: NativeEvidenceSelection::new(import, event, 0).unwrap(),
        receipt,
        wire,
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_returns_exact_selected_messages_after_store_reopen() {
    let Admitted {
        mut run,
        memory,
        evidence,
        selection,
        receipt,
        wire,
    } = Box::pin(admitted()).await;
    let import = selection.import_id();
    let event = selection.event_id();
    drop(run.store);
    run.store = fixture::reopen(&run.all)
        .await
        .with_mcap_catalog(run.catalog.clone())
        .unwrap();
    let read = run
        .store
        .read_source_import_evidence(
            memory.secret(),
            evidence.secret(),
            NativeEvidenceSelection::new(import, event, 0).unwrap(),
            &mut run.owner,
        )
        .await
        .unwrap();
    assert_eq!(read.source().import_id(), import);
    assert_eq!(read.source().event_id(), event);
    assert_eq!(read.source().topic(), "/camera/front/raw");
    assert_eq!(read.source().messages().len(), 2);
    assert_eq!(read.receipt_revision(), receipt.receipt_revision);
    assert_eq!(read.receipt_sha256().as_slice(), receipt.receipt_sha256);
    let original = fixture::bytes(&run.all["selected_member_base64"]);
    let projection = read.projection();
    assert_ne!(projection.bytes, original);
    assert_eq!(
        projection.source_byte_integrity_sha256.as_bytes(),
        &Sha256::digest(&original)[..]
    );
    let originals = engram_mcap_adapter::index_bytes(&original, None, &index_limits()).unwrap();
    let selected =
        engram_mcap_adapter::index_bytes(&projection.bytes, None, &index_limits()).unwrap();
    assert_eq!(selected.channels.len(), 1);
    assert_eq!(selected.channels[0].topic, "/camera/front/raw");
    assert_eq!(selected.messages.len(), 2);
    let channel = originals
        .channels
        .iter()
        .find(|channel| channel.topic == "/camera/front/raw")
        .unwrap()
        .id;
    for (actual, expected) in selected.messages.iter().zip(
        originals
            .messages
            .iter()
            .filter(|message| message.channel_id == channel),
    ) {
        assert_eq!(actual.sequence, expected.sequence);
        assert_eq!(actual.log_time_ns, expected.log_time_ns);
        assert_eq!(actual.publish_time_ns, expected.publish_time_ns);
        assert_eq!(actual.data_bytes, expected.data_bytes);
        assert_eq!(actual.data_byte_sha256, expected.data_byte_sha256);
    }
    assert_eq!(
        run.store
            .get_source_import(run.grants[2].secret(), import)
            .await
            .unwrap(),
        Some(wire)
    );
    let admin = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    assert_eq!(admin.query_one("SELECT count(*) FROM engram.events WHERE event_type IN ('engram.homewalk.candidates.proposed','engram.homewalk.review.recorded')", &[]).await.unwrap().get::<_,i64>(0), 0);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_evidence_http_returns_correlated_metadata_and_selected_mcap() {
    use axum::{
        body::{to_bytes, Body},
        http::{Request, StatusCode},
    };
    use tokio::sync::Mutex;
    use tower::ServiceExt as _;
    let Admitted {
        run,
        memory,
        evidence,
        selection,
        receipt,
        ..
    } = Box::pin(admitted()).await;
    let path = format!(
        "/v1/homewalk/source-imports/{}/evidence/{}/0",
        selection.import_id(),
        selection.event_id()
    );
    let router = engram_hub::http::homewalk::router_with_native_import(
        Arc::new(Mutex::new(run.store)),
        fixture::profile(),
        run.owner,
    );
    let request = |suffix: &str| {
        Request::builder()
            .uri(format!("{path}{suffix}"))
            .header(
                "x-engram-memory-capability",
                memory.secret().expose_header(),
            )
            .header(
                "x-engram-evidence-capability",
                evidence.secret().expose_header(),
            )
            .header(
                "x-engram-homewalk-contract",
                "engram.homewalk-source-evidence/v1",
            )
            .body(Body::empty())
            .unwrap()
    };
    let metadata = router.clone().oneshot(request("")).await.unwrap();
    assert_eq!(metadata.status(), StatusCode::OK);
    assert_eq!(metadata.headers()["cache-control"], "no-store");
    let report: serde_json::Value =
        serde_json::from_slice(&to_bytes(metadata.into_body(), 1_048_576).await.unwrap()).unwrap();
    assert_eq!(
        report["contract_version"],
        "engram.homewalk-source-evidence/v1"
    );
    assert_eq!(report["import_id"], selection.import_id().to_string());
    assert_eq!(report["event_id"], selection.event_id().to_string());
    assert_eq!(
        report["receipt_revision"],
        receipt.receipt_revision.to_string()
    );
    let scope = receipt.scope.as_ref().unwrap();
    assert_eq!(
        report["scope"]["tenant_id"],
        Uuid::from_slice(&scope.tenant_id).unwrap().to_string()
    );
    assert_eq!(
        report["scope"]["site_id"],
        Uuid::from_slice(&scope.site_id).unwrap().to_string()
    );
    assert_eq!(report["scope"]["purpose"], scope.purpose);
    assert_eq!(report["scope"]["privacy_class"], scope.privacy_class);
    assert_eq!(report["messages"].as_array().unwrap().len(), 2);
    let response = router.oneshot(request("/mcap")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/mcap");
    assert_eq!(
        response.headers()["x-engram-projection-sha256"]
            .to_str()
            .unwrap(),
        report["projection_sha256"].as_str().unwrap()
    );
    let bytes = to_bytes(response.into_body(), 67_108_864).await.unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        report["projection_sha256"]
    );
    assert_eq!(bytes.len().to_string(), report["projection_bytes"]);
    let actual = engram_mcap_adapter::index_bytes(&bytes, None, &index_limits()).unwrap();
    assert_eq!(actual.messages.len(), 2);
    assert_eq!(actual.channels.len(), 1);
    assert_eq!(actual.channels[0].topic, "/camera/front/raw");
    // Retain owned source files until the requests finish.
    drop(run.directory);
}
