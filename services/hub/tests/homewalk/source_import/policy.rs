//! Current policy denial precedes public body reads and permanent-key interpretation.
use super::{fixture, inputs, request, setup, Error, NativeImportOwner};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use prost::Message;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tokio::sync::Mutex;
use tower::ServiceExt as _;

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn source_only_current_policy_denial_precedes_body_and_key_or_command_decoding() {
    let all = inputs();
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        request: old,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_source_inputs(&all).await;
    let wire = request(&all, old.source_verification_event_id).encode_to_vec();
    let mut owner = NativeImportOwner::from_local_sources(
        &fixture::context(&all),
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::aa9_installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    // Disposable policy-owner visibility injection; no production policy update.
    admin.batch_execute("CREATE POLICY source_import_hide_current_policy ON engram.site_event_local_policy AS RESTRICTIVE FOR SELECT TO engram_app USING (false)").await.unwrap();
    let invalid_key = store
        .reconcile_source_import(grants[2].secret(), "invalid key", &wire, &mut owner)
        .await;
    let invalid_command = store
        .reconcile_source_import(grants[2].secret(), "valid-key", b"invalid", &mut owner)
        .await;
    let router = engram_hub::http::homewalk::router_with_native_import(
        Arc::new(Mutex::new(store)),
        fixture::profile(),
        owner,
    );
    for (method, path) in [
        ("POST", "/v1/homewalk/source-imports"),
        ("GET", "/v1/homewalk/source-imports/invalid"),
    ] {
        let polled = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&polled);
        let body = Body::from_stream(tokio_stream::iter(std::iter::once_with(move || {
            observed.store(true, Ordering::SeqCst);
            Ok::<_, std::io::Error>(axum::body::Bytes::from_static(b"invalid"))
        })));
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header(
                        "x-engram-import-capability",
                        grants[2].secret().expose_header(),
                    )
                    .header(
                        "x-engram-homewalk-contract",
                        "engram.homewalk-source-import/v1",
                    )
                    .header("idempotency-key", "valid-key")
                    .header("content-type", "application/x-protobuf")
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!polled.load(Ordering::SeqCst));
    }
    assert_eq!(invalid_key, Err(Error::AccessDenied));
    assert_eq!(invalid_command, Err(Error::AccessDenied));
    for table in [
        "homewalk_imports",
        "homewalk_import_keys",
        "homewalk_import_receipts",
    ] {
        assert_eq!(
            admin
                .query_one(&format!("SELECT count(*) FROM engram.{table}"), &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
    }
}
