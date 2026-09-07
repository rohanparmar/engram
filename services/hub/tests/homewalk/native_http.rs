//! Actual optional HTTP composition of the native import owner.

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use engram_core::homewalk_ingest::VERIFIED_IMPORT_VERSION;
use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt};
use engram_hub::homewalk::admission::{
    HomewalkAdmissionStore, IssuedCapability, NativeImportOwner,
};
use engram_hub::http::homewalk;
use prost::Message;
use tokio::sync::Mutex;
use tower::ServiceExt;

use super::{fixture, setup};

fn post(secret: &str, wire: &[u8]) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/v2/homewalk/imports")
        .header("x-engram-import-capability", secret)
        .header("x-engram-homewalk-contract", VERIFIED_IMPORT_VERSION)
        .header("idempotency-key", "native-http-tracer")
        .header("content-type", "application/x-protobuf")
        .body(Body::from(wire.to_vec()))
        .unwrap()
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_explicit_owner_verifies_originals_and_retries_exactly() {
    let fixture = HttpFixture::new().await;
    let first = fixture.app.clone().oneshot(fixture.post()).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers()["cache-control"], "no-store");
    let exact = to_bytes(first.into_body(), 1_048_576).await.unwrap();
    let receipt = HomewalkImportReceipt::decode(exact.as_ref()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(receipt.entity_mappings.is_empty());
    assert!(receipt.claim_ids.is_empty());
    assert!(receipt.projection_receipt_ids.is_empty());
    let repeated = fixture.app.clone().oneshot(fixture.post()).await.unwrap();
    assert_eq!(repeated.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(repeated.into_body(), 1_048_576).await.unwrap(),
        exact
    );
}

struct HttpFixture {
    all: serde_json::Value,
    app: axum::Router,
    store: Arc<Mutex<HomewalkAdmissionStore<'static>>>,
    grants: Vec<IssuedCapability>,
    wire: Vec<u8>,
    directory: fixture::Directory,
}

impl HttpFixture {
    async fn new() -> Self {
        let all = fixture::fixture();
        let fixture::Prepared {
            store,
            journal,
            grants,
            request,
            directory,
            document_manifest,
            document_policy,
        } = fixture::prepare(&all).await;
        let owner = NativeImportOwner::from_local_sources(
            &fixture::context(&all),
            &document_manifest,
            &directory.0,
            document_policy,
            fixture::installation(&all),
            journal,
            fixture::limits(),
        )
        .unwrap();
        let store = Arc::new(Mutex::new(store));
        let app = homewalk::router_with_native_import(store.clone(), fixture::profile(), owner);
        Self {
            all,
            app,
            store,
            grants,
            wire: request.encode_to_vec(),
            directory,
        }
    }

    fn post(&self) -> Request<Body> {
        post(&self.grants[2].secret().expose_header(), &self.wire)
    }

    async fn import(&self) -> (Vec<u8>, HomewalkImportReceipt) {
        let response = self.app.clone().oneshot(self.post()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1_048_576)
            .await
            .unwrap()
            .to_vec();
        let receipt = HomewalkImportReceipt::decode(bytes.as_slice()).unwrap();
        (bytes, receipt)
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_default_router_does_not_implicitly_install_native_owner() {
    let fixture = HttpFixture::new().await;
    let default = homewalk::router(fixture.store.clone());
    let response = default.oneshot(fixture.post()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let receipt =
        HomewalkImportReceipt::decode(to_bytes(response.into_body(), 1_048_576).await.unwrap())
            .unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::EvidencePending as i32);
    assert!(receipt.verified_evidence_ids.is_empty());
    let (_, native) = fixture.import().await;
    assert_eq!(native.import_id, receipt.import_id);
    assert_eq!(native.phase, HomewalkImportPhase::ReviewPending as i32);
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_reopens_missing_and_tampered_originals() {
    let fixture = HttpFixture::new().await;
    let (_, original) = fixture.import().await;
    assert_eq!(original.phase, HomewalkImportPhase::ReviewPending as i32);
    let source = fixture.directory.0.join("document-0.bin");
    let retained = fixture.directory.0.join("retained-archive.bin");
    std::fs::rename(&source, &retained).unwrap();
    let (_, pending) = fixture.import().await;
    assert_eq!(pending.phase, HomewalkImportPhase::EvidencePending as i32);
    assert_eq!(pending.import_id, original.import_id);
    std::fs::rename(&retained, &source).unwrap();
    let (_, restored) = fixture.import().await;
    assert_eq!(restored.phase, HomewalkImportPhase::ReviewPending as i32);
    let mut changed = std::fs::read(&source).unwrap();
    changed[0] ^= 1;
    std::fs::write(&source, changed).unwrap();
    let (_, corrupt) = fixture.import().await;
    assert_eq!(corrupt.phase, HomewalkImportPhase::Quarantined as i32);
    assert_eq!(corrupt.import_id, original.import_id);
    assert!(corrupt.claim_ids.is_empty());
    assert!(corrupt.projection_receipt_ids.is_empty());
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_withdrawal_denies_use_but_not_authorized_metadata() {
    let fixture = HttpFixture::new().await;
    let (exact, original) = fixture.import().await;
    let mut receiver = fixture::withdrawal_receiver(&fixture.all).await;
    let consent = &fixture.all["consent"];
    receiver
        .append(
            consent["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(consent["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let response = fixture.app.clone().oneshot(fixture.post()).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let import_id = uuid::Uuid::from_slice(&original.import_id).unwrap();
    let get = Request::builder()
        .uri(format!("/v2/homewalk/imports/{import_id}"))
        .header(
            "x-engram-import-capability",
            fixture.grants[2].secret().expose_header(),
        )
        .header("x-engram-homewalk-contract", VERIFIED_IMPORT_VERSION)
        .body(Body::empty())
        .unwrap();
    let response = fixture.app.oneshot(get).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        to_bytes(response.into_body(), 1_048_576)
            .await
            .unwrap()
            .as_ref(),
        exact
    );
}

struct NeverPolledBody;
impl http_body::Body for NeverPolledBody {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        panic!("unauthorized or invalid native request body must not be polled")
    }
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_authorizes_and_validates_headers_before_polling_body() {
    let fixture = HttpFixture::new().await;
    let model =
        post(&fixture.grants[1].secret().expose_header(), &[]).map(|_| Body::new(NeverPolledBody));
    let response = fixture.app.clone().oneshot(model).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let mut missing = fixture.post().map(|_| Body::new(NeverPolledBody));
    missing.headers_mut().remove("x-engram-import-capability");
    assert_eq!(
        fixture.app.clone().oneshot(missing).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    let mut version = fixture.post().map(|_| Body::new(NeverPolledBody));
    version.headers_mut().insert(
        "x-engram-homewalk-contract",
        "engram.homewalk-import/v1".parse().unwrap(),
    );
    assert_eq!(
        fixture.app.clone().oneshot(version).await.unwrap().status(),
        StatusCode::BAD_REQUEST
    );
    let mut duplicate = fixture.post().map(|_| Body::new(NeverPolledBody));
    duplicate.headers_mut().append(
        "x-engram-import-capability",
        fixture.grants[2].secret().expose_header().parse().unwrap(),
    );
    assert_eq!(
        fixture
            .app
            .clone()
            .oneshot(duplicate)
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    fixture
        .store
        .lock()
        .await
        .revoke(fixture.grants[2].grant_id())
        .await
        .unwrap();
    let revoked = fixture.post().map(|_| Body::new(NeverPolledBody));
    assert_eq!(
        fixture.app.oneshot(revoked).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_http_rechecks_controller_after_body_read() {
    let fixture = HttpFixture::new().await;
    let (body_sent, body_received) = tokio::sync::mpsc::channel(1);
    let body =
        http_body_util::StreamBody::new(tokio_stream::wrappers::ReceiverStream::new(body_received));
    let request = fixture.post().map(|_| Body::new(body));
    let response = tokio::spawn(fixture.app.clone().oneshot(request));
    // Channel capacity only becomes available after the HTTP boundary polls it.
    // Its second frame is held until revocation commits, so admission is
    // initially valid but the resumed native operation must reject it.
    body_sent
        .send(Ok::<_, std::convert::Infallible>(http_body::Frame::data(
            axum::body::Bytes::new(),
        )))
        .await
        .unwrap();
    let capacity = tokio::time::timeout(std::time::Duration::from_secs(5), body_sent.reserve())
        .await
        .unwrap()
        .unwrap();
    fixture
        .store
        .lock()
        .await
        .revoke(fixture.grants[2].grant_id())
        .await
        .unwrap();
    capacity.send(Ok(http_body::Frame::data(axum::body::Bytes::from(
        fixture.wire,
    ))));
    drop(body_sent);
    assert_eq!(
        response.await.unwrap().unwrap().status(),
        StatusCode::FORBIDDEN
    );
}
