//! Installed public CLI across actual receiver process recreation; synthetic originals.
//! No producer outbox, database restart, positive qualification or complete X-01.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    response::Response,
    routing::post,
    Router,
};
use engram_core::proto::{
    HomewalkImportPhase, HomewalkImportReceipt, HomewalkVerifiedImportRequest, Scope,
};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use prost::Message;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use uuid::Uuid;

use super::client::{assert_status, install_cli, inventory, remote_refusal, Cli};
use super::{fixture, setup, Process, StartupFiles};

type PostedCommands = Vec<(String, Vec<u8>)>;

#[derive(Clone)]
pub(super) struct Relay {
    pub(super) upstream: SocketAddr,
    pub(super) path: String,
    pub(super) posts: Arc<Mutex<PostedCommands>>,
    pub(super) drop_success: Arc<AtomicBool>,
    pub(super) receipt_path: PathBuf,
}

// Only the public HTTP transport is altered. The receipt must come from the
// actual binary after its owner completed; none of its bytes reach the first CLI.
async fn forward(State(relay): State<Relay>, request: Request) -> Response {
    tokio::time::timeout(Duration::from_secs(35), async {
        let (mut parts, body) = request.into_parts();
        let key = parts.headers.get("idempotency-key").map_or_else(
            || parts.uri.path().to_owned(),
            |value| value.to_str().unwrap().to_owned(),
        );
        let bytes = to_bytes(body, 1_048_576).await.unwrap();
        relay.posts.lock().await.push((key, bytes.to_vec()));
        parts.uri = format!("http://{}{}", relay.upstream, relay.path)
            .parse()
            .unwrap();
        parts.headers.insert(
            axum::http::header::HOST,
            relay.upstream.to_string().parse().unwrap(),
        );
        let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
        let response = client
            .request(Request::from_parts(parts, Body::from(bytes)))
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        let bytes = to_bytes(Body::new(body), 1_048_576).await.unwrap();
        if parts.status == 200 && relay.drop_success.swap(false, Ordering::SeqCst) {
            assert!(!bytes.is_empty());
            std::fs::write(&relay.receipt_path, &bytes).unwrap();
            Response::from_parts(
                parts,
                Body::from_stream(tokio_stream::iter([Err::<axum::body::Bytes, _>(
                    std::io::Error::other("injected committed response loss"),
                )])),
            )
        } else {
            Response::from_parts(parts, Body::from(bytes))
        }
    })
    .await
    .expect("test HTTP forwarding must finish within the import deadline")
}

pub(super) struct Forwarder {
    pub(super) base: String,
    task: tokio::task::JoinHandle<()>,
}

impl Forwarder {
    pub(super) async fn start(relay: Relay) -> Self {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new()
            .route(&relay.path, post(forward))
            .with_state(relay);
        Self {
            base,
            task: tokio::spawn(async move { axum::serve(listener, app).await.unwrap() }),
        }
    }

    pub(super) async fn stop(mut self) {
        self.task.abort();
        assert!((&mut self.task).await.unwrap_err().is_cancelled());
    }
}

impl Drop for Forwarder {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn invoke(cli: &Cli, base: &str, secret: &str, receipt: bool) -> (bool, Vec<u8>, Vec<u8>) {
    // Reload the caller's permanent key for every new process. GET's ID comes
    // only from a receipt already delivered to this caller, never from SQL.
    let key = std::fs::read_to_string(cli.installation.0.join("permanent-key.txt")).unwrap();
    let import = receipt.then(|| {
        let wire = std::fs::read(cli.installation.0.join("receipt.pb")).unwrap();
        let retained = HomewalkImportReceipt::decode(wire.as_slice()).unwrap();
        Uuid::from_slice(&retained.import_id).unwrap()
    });
    cli.invoke_with_key(base, secret, import, &key).await
}

fn retained_files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file());
            let path = entry.path();
            let digest = Sha256::digest(std::fs::read(&path).unwrap()).to_vec();
            (entry.file_name().into(), digest)
        })
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn stop(process: &mut Process, configuration: &StartupFiles, secret: &str) -> u32 {
    let id = process.child.id();
    let diagnostics = process.stop();
    assert!(process.child.try_wait().unwrap().is_some());
    configuration.assert_redacted(&diagnostics);
    assert!(!diagnostics.contains(secret));
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual local Hub binary and installed CLI through dedicated disposable PostgreSQL"]
async fn native_installed_client_reconciles_after_receiver_process_restart() {
    journey(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual database process restart requires single-selector owned container and volume"]
async fn native_installed_client_reconciles_after_database_process_restart() {
    journey(true).await;
}

async fn database_identity(admin: &tokio_postgres::Client) -> (String, String, String) {
    let row = admin.query_one("SELECT pg_postmaster_start_time()::text, (pg_control_system()).system_identifier::text, (SELECT oid::text FROM pg_database WHERE datname = current_database())", &[]).await.unwrap();
    (row.get(0), row.get(1), row.get(2))
}

pub(super) async fn restart_owned_database(
    admin: tokio_postgres::Client,
) -> tokio_postgres::Client {
    let before = database_identity(&admin).await;
    drop(admin);
    let proof = tokio::task::spawn_blocking(|| {
        let descriptor = std::env::var("ENGRAM_NATIVE_DB_RESTART_DESCRIPTOR")
            .expect("only the dedicated owned-container harness may restart PostgreSQL");
        let output = std::process::Command::new("python3")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/site-ledger/owned_restart.py"
            ))
            .arg(descriptor)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "owned PostgreSQL restart failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    })
    .await
    .unwrap();
    assert_eq!(proof["observed_stopped"], true);
    assert_eq!(proof["database_unavailable_observed"], true);
    assert_eq!(proof["ready"], true);
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let after = database_identity(&admin).await;
    assert_ne!(
        before.0, after.0,
        "PostgreSQL postmaster must actually change"
    );
    assert_eq!(
        (&before.1, &before.2),
        (&after.1, &after.2),
        "same cluster and database must survive"
    );
    println!(
        "native_database_restart_proof={}",
        serde_json::json!({"resource": proof, "before": before, "after": after})
    );
    admin
}

#[allow(
    clippy::too_many_lines,
    reason = "keep persisted caller input, actual restarts and current-state refusals in one ordered acceptance"
)]
async fn journey(restart_database: bool) {
    let cli = tokio::task::spawn_blocking(install_cli).await.unwrap();
    let all = fixture::fixture();
    let prepared = fixture::prepare(&all).await;
    let configuration = StartupFiles::new(&all, &prepared).await;
    let context = fixture::context(&all);
    std::fs::write(&cli.command, prepared.request.encode_to_vec()).unwrap();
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
    let key_path = cli.installation.0.join("permanent-key.txt");
    std::fs::write(&key_path, "native-installed-cold-permanent-key").unwrap();
    let caller_inputs =
        [&cli.command, &cli.scope, &key_path].map(|path| std::fs::read(path).unwrap());
    let secret = prepared.grants[2].secret().expose_header();
    let grant = prepared.grants[2].grant_id();
    // Setup is finished. Keep only original files alive, not an in-process
    // admission/consent owner. Every receiving owner below belongs to a child.
    let fixture::Prepared {
        store,
        journal,
        directory: _originals,
        ..
    } = prepared;
    drop((store, journal));
    let originals = retained_files(&configuration.root);
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before_import = inventory(&admin).await;
    let mut receiver = Process::start(configuration.command());
    let oracle_receipt = cli.installation.0.join("undelivered-receipt-oracle.pb");
    let posts = Arc::new(Mutex::new(Vec::new()));
    let forwarder = Forwarder::start(Relay {
        upstream: receiver.address,
        path: "/v2/homewalk/imports".into(),
        posts: Arc::clone(&posts),
        drop_success: Arc::new(AtomicBool::new(true)),
        receipt_path: oracle_receipt.clone(),
    })
    .await;
    let lost = invoke(&cli, &forwarder.base, &secret, false).await;
    assert!(!lost.0 && lost.1.is_empty());
    let error: serde_json::Value = serde_json::from_slice(&lost.2).unwrap();
    assert_eq!(error["error"]["outcome_unknown"], true);
    assert!(
        ["INVALID_RESPONSE", "NETWORK_ERROR"].contains(&error["error"]["code"].as_str().unwrap())
    );
    assert_eq!(
        *posts.lock().await,
        vec![(
            std::fs::read_to_string(&key_path).unwrap(),
            std::fs::read(&cli.command).unwrap()
        )],
        "the installed client must dispatch the exact command once without hidden retry"
    );
    forwarder.stop().await;
    let exact = std::fs::read(&oracle_receipt).unwrap();
    let receipt = HomewalkImportReceipt::decode(exact.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert_eq!(receipt.verified_evidence_ids.len(), 11);
    assert!(receipt.entity_mappings.is_empty());
    assert!(receipt.claim_ids.is_empty() && receipt.projection_receipt_ids.is_empty());
    let committed = inventory(&admin).await;
    // REVIEW_PENDING may retain admitted Events/evidence and its import journal,
    // but the first dispatch must not create canonical memory or identity state.
    for (table, rows) in &before_import {
        if matches!(table.as_str(), "entities" | "homewalk_external_identities")
            || [
                "claim",
                "belief",
                "entity_",
                "identity_",
                "homewalk_identity_",
            ]
            .iter()
            .any(|prefix| table.starts_with(prefix))
        {
            let after = committed.iter().find(|(name, _)| name == table).unwrap();
            assert_eq!(
                &after.1, rows,
                "first import changed canonical table {table}"
            );
        }
    }
    let first_pid = stop(&mut receiver, &configuration, &secret);
    if restart_database {
        admin = restart_owned_database(admin).await;
        assert_eq!(inventory(&admin).await, committed);
        assert_eq!(retained_files(&configuration.root), originals);
    }
    receiver = Process::start(configuration.command());
    assert_ne!(receiver.child.id(), first_pid);
    assert_eq!(retained_files(&configuration.root), originals);
    assert_eq!(inventory(&admin).await, committed);
    let base = format!("http://{}", receiver.address);
    let reconciled = invoke(&cli, &base, &secret, false).await;
    assert!(reconciled.0 && reconciled.2.is_empty());
    assert_eq!(reconciled.1, exact);
    let caller_receipt = HomewalkImportReceipt::decode(reconciled.1.as_slice()).unwrap();
    assert_status(&cli, &base, &secret, &caller_receipt).await;
    assert_eq!(inventory(&admin).await, committed);
    std::fs::write(cli.installation.0.join("receipt.pb"), &reconciled.1).unwrap();
    let historical = invoke(&cli, &base, &secret, true).await;
    assert!(historical.0 && historical.2.is_empty());
    assert_eq!(historical.1, std::fs::read(&oracle_receipt).unwrap());
    assert_eq!(inventory(&admin).await, committed);
    let mut changed = HomewalkVerifiedImportRequest::decode(caller_inputs[0].as_slice()).unwrap();
    changed
        .import_request
        .as_mut()
        .unwrap()
        .source_session_id
        .push_str("-changed");
    std::fs::write(&cli.command, changed.encode_to_vec()).unwrap();
    remote_refusal(&invoke(&cli, &base, &secret, false).await, 409);
    std::fs::write(&cli.command, &caller_inputs[0]).unwrap();
    assert_eq!(inventory(&admin).await, committed);
    let second_pid = stop(&mut receiver, &configuration, &secret);
    let mut withdrawal = fixture::withdrawal_receiver(&all).await;
    withdrawal
        .append(
            all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
            &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
        )
        .await
        .unwrap();
    drop(withdrawal);
    let withdrawn = inventory(&admin).await;
    receiver = Process::start(configuration.command());
    assert_ne!(receiver.child.id(), second_pid);
    let base = format!("http://{}", receiver.address);
    remote_refusal(&invoke(&cli, &base, &secret, false).await, 403);
    let historical = invoke(&cli, &base, &secret, true).await;
    assert!(historical.0 && historical.2.is_empty());
    assert_eq!(historical.1, std::fs::read(&oracle_receipt).unwrap());
    assert_eq!(inventory(&admin).await, withdrawn);
    let third_pid = stop(&mut receiver, &configuration, &secret);
    let mut control = fixture::reopen(&all).await;
    control.revoke(grant).await.unwrap();
    drop(control);
    let revoked = inventory(&admin).await;
    receiver = Process::start(configuration.command());
    assert_ne!(receiver.child.id(), third_pid);
    remote_refusal(
        &invoke(&cli, &format!("http://{}", receiver.address), &secret, true).await,
        403,
    );
    remote_refusal(
        &cli.status(
            &format!("http://{}", receiver.address),
            &secret,
            Uuid::from_slice(&caller_receipt.import_id).unwrap(),
        )
        .await,
        403,
    );
    assert_eq!(inventory(&admin).await, revoked);
    assert_eq!(retained_files(&configuration.root), originals);
    assert_eq!(
        [&cli.command, &cli.scope, &key_path].map(|path| std::fs::read(path).unwrap()),
        caller_inputs
    );
    assert_eq!(
        std::fs::read(cli.installation.0.join("receipt.pb")).unwrap(),
        std::fs::read(&oracle_receipt).unwrap()
    );
    stop(&mut receiver, &configuration, &secret);
}
