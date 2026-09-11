//! Fresh public Python processes against real configured native Hub admission.
//! The dropped response is injected only after the actual router has committed.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    middleware::{self, Next},
    response::Response,
    Router,
};
use engram_core::proto::{HomewalkImportPhase, HomewalkImportReceipt, Scope};
use engram_hub::{homewalk::admission::NativeImportOwner, http::homewalk};
use prost::Message;
use tokio::sync::Mutex;
use uuid::Uuid;

// Shared setup modules intentionally expose helpers used by several independent
// integration targets; this target uses only the real native import composition.
#[allow(
    dead_code,
    reason = "shared native fixture also serves other integration targets"
)]
#[path = "homewalk/native_import_fixture.rs"]
mod fixture;
#[allow(
    dead_code,
    reason = "shared consent fixture also serves other integration targets"
)]
#[path = "homewalk/current_consent_setup.rs"]
mod setup;

#[path = "homewalk/import_client_support.rs"]
mod client;
use client::{install_cli, inventory, remote_refusal, KEY};
#[derive(Default)]
struct Observed {
    posts: Vec<(String, Vec<u8>)>,
    committed_receipt: Option<Vec<u8>>,
}
#[derive(Clone)]
struct Boundary {
    drop_first_success: Arc<AtomicBool>,
    observed: Arc<Mutex<Observed>>,
}
async fn observe(State(boundary): State<Boundary>, request: Request, next: Next) -> Response {
    let is_post = request.method() == axum::http::Method::POST;
    let request = if is_post {
        let (parts, body) = request.into_parts();
        let key = parts.headers["idempotency-key"]
            .to_str()
            .unwrap()
            .to_owned();
        let bytes = to_bytes(body, 1_048_576).await.unwrap();
        boundary
            .observed
            .lock()
            .await
            .posts
            .push((key, bytes.to_vec()));
        Request::from_parts(parts, Body::from(bytes))
    } else {
        request
    };
    let response = next.run(request).await;
    if is_post
        && response.status() == 200
        && boundary.drop_first_success.swap(false, Ordering::SeqCst)
    {
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(body, 1_048_576).await.unwrap();
        assert!(!bytes.is_empty());
        boundary.observed.lock().await.committed_receipt = Some(bytes.to_vec());
        // A real owner response exists, but none of its receipt bytes reach the client.
        Response::from_parts(
            parts,
            Body::from_stream(tokio_stream::iter([Err::<axum::body::Bytes, _>(
                std::io::Error::other("injected lost response"),
            )])),
        )
    } else {
        response
    }
}
struct Server {
    base: String,
    task: tokio::task::JoinHandle<()>,
}
impl Server {
    async fn start(app: Router) -> Self {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { base, task }
    }
    async fn stop(mut self) {
        self.task.abort();
        assert!((&mut self.task).await.unwrap_err().is_cancelled());
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep committed lost-response replay, exact receipts and actual authority transitions in one ordered fixture"
)]
#[tokio::test]
#[ignore = "actual configured Hub and fresh Python CLI through disposable PostgreSQL"]
async fn native_import_python_cli_reconciles_lost_response_and_current_authority() {
    let cli = tokio::task::spawn_blocking(install_cli).await.unwrap();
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
    let context = fixture::context(&all);
    let owner = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let store = Arc::new(Mutex::new(store));
    let boundary = Boundary {
        drop_first_success: Arc::new(AtomicBool::new(true)),
        observed: Arc::new(Mutex::new(Observed::default())),
    };
    let app = homewalk::router_with_native_import(Arc::clone(&store), fixture::profile(), owner)
        .layer(middleware::from_fn_with_state(boundary.clone(), observe));
    let server = Server::start(app.clone()).await;
    let wire = request.encode_to_vec();
    std::fs::write(&cli.command, &wire).unwrap();
    std::fs::write(
        &cli.scope,
        Scope {
            tenant_id: context.tenant_id().as_bytes().to_vec(),
            site_id: context.site_id().as_bytes().to_vec(),
            purpose: context.purpose().into(),
            privacy_class: context.privacy_class() as i32,
            ..Scope::default()
        }
        .encode_to_vec(),
    )
    .unwrap();
    let secret = grants[2].secret().expose_header();
    let lost = cli.invoke(&server.base, &secret, None).await;
    assert!(!lost.0);
    assert!(lost.1.is_empty());
    let error: serde_json::Value = serde_json::from_slice(&lost.2).unwrap();
    assert_eq!(error["error"]["outcome_unknown"], true);
    assert!(
        ["INVALID_RESPONSE", "NETWORK_ERROR"].contains(&error["error"]["code"].as_str().unwrap())
    );
    let exact = boundary
        .observed
        .lock()
        .await
        .committed_receipt
        .clone()
        .expect("actual owner committed before injected loss");
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    let import = Uuid::from_slice(&receipt.import_id).unwrap();
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let committed = inventory(&admin).await;
    // Restart the TCP listener; keep actual configured owner state. This is not a DB/process restart.
    server.stop().await;
    let server = Server::start(app).await;
    for selected in [None, Some(import), None] {
        let output = cli.invoke(&server.base, &secret, selected).await;
        assert!(output.0, "fresh client must recover exact retained receipt");
        assert!(output.2.is_empty());
        assert_eq!(output.1, exact);
        assert_eq!(inventory(&admin).await, committed);
    }
    {
        let observed = boundary.observed.lock().await;
        assert_eq!(
            observed.posts.len(),
            3,
            "client must not silently retry an ambiguous request"
        );
        assert!(observed
            .posts
            .iter()
            .all(|(key, body)| key == KEY && body == &wire));
    }
    let delivered = cli.invoke(&server.base, &secret, Some(import)).await;
    assert!(delivered.0 && delivered.2.is_empty());
    let caller_receipt = HomewalkImportReceipt::decode(delivered.1.as_slice()).unwrap();
    client::assert_status(&cli, &server.base, &secret, &caller_receipt).await;
    assert_eq!(inventory(&admin).await, committed);
    let mut changed = request.clone();
    changed
        .import_request
        .as_mut()
        .unwrap()
        .source_session_id
        .push_str("-changed");
    std::fs::write(&cli.command, changed.encode_to_vec()).unwrap();
    remote_refusal(&cli.invoke(&server.base, &secret, None).await, 409);
    std::fs::write(&cli.command, &wire).unwrap();
    remote_refusal(
        &cli.invoke(&server.base, &grants[1].secret().expose_header(), None)
            .await,
        403,
    );
    assert_eq!(inventory(&admin).await, committed);
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    let withdrawn = inventory(&admin).await;
    remote_refusal(&cli.invoke(&server.base, &secret, None).await, 403);
    let historical = cli.invoke(&server.base, &secret, Some(import)).await;
    assert!(historical.0);
    assert!(historical.2.is_empty());
    assert_eq!(historical.1, exact);
    assert_eq!(inventory(&admin).await, withdrawn);
    store
        .lock()
        .await
        .revoke(grants[2].grant_id())
        .await
        .unwrap();
    let revoked = inventory(&admin).await;
    remote_refusal(&cli.invoke(&server.base, &secret, Some(import)).await, 403);
    remote_refusal(&cli.status(&server.base, &secret, import).await, 403);
    assert_eq!(inventory(&admin).await, revoked);
    server.stop().await;
}
