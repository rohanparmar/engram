//! Actual HTTP/owner/native scheduling with an explicit byte-preserving latency proxy.
use super::{fixture, source};
use engram_core::demo::{self, gateway_frame::Payload, ProcessRole};
use engram_hub::mission::MissionStore;
use engram_inspector_api::swarm::{
    driver::NativeMissionDriver,
    gateway::{GatewayBinding, GatewayCredentials, NativeGatewayClockSource},
    mission::{router, MissionApiConfig, MissionApiState, MissionSessionConfig},
};
use prost::Message as _;
use serde_json::json;
use std::{
    os::unix::fs::PermissionsExt as _,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpStream, UnixListener, UnixStream},
    sync::{Mutex, Notify},
};
const TOKEN: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

async fn frame(stream: &mut UnixStream) -> std::io::Result<Vec<u8>> {
    let size = stream.read_u32().await?;
    assert!((1..=1_048_576).contains(&size));
    let mut bytes = vec![0; size as usize];
    stream.read_exact(&mut bytes).await?;
    Ok(bytes)
}

async fn relay(mut client: UnixStream, upstream: &Path, delayed: Arc<AtomicUsize>) {
    let mut native = UnixStream::connect(upstream).await.unwrap();
    while let Ok(bytes) = frame(&mut client).await {
        let request = demo::GatewayFrame::decode(bytes.as_slice()).unwrap();
        native
            .write_u32(bytes.len().try_into().unwrap())
            .await
            .unwrap();
        native.write_all(&bytes).await.unwrap();
        let reply = frame(&mut native).await.unwrap();
        if matches!(request.payload, Some(Payload::Reconcile(_))) {
            // Test-only transport delay; the native World keeps advancing.
            // The signed original reply is forwarded byte for byte.
            delayed.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }
        client
            .write_u32(reply.len().try_into().unwrap())
            .await
            .unwrap();
        client.write_all(&reply).await.unwrap();
    }
}

#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "one owned actual HTTP/native concurrency fixture with explicit injected transport latency"
)]
pub async fn qualify(
    store: MissionStore<'static>,
    f: &fixture::Fixture,
    binding: GatewayBinding,
    operator: GatewayCredentials,
    driver: GatewayCredentials,
    journal: &Path,
    evidence: &Path,
) -> MissionStore<'static> {
    let proxy_path = journal.parent().unwrap().join("latency.sock");
    let listener = UnixListener::bind(&proxy_path).unwrap();
    std::fs::set_permissions(&proxy_path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let upstream = driver.socket_path.clone();
    let delayed = Arc::new(AtomicUsize::new(0));
    let delays = delayed.clone();
    let proxy = tokio::spawn(async move {
        let mut clients = tokio::task::JoinSet::new();
        loop {
            let (client, _) = listener.accept().await.unwrap();
            let upstream = upstream.clone();
            let delays = delays.clone();
            clients.spawn(async move { relay(client, &upstream, delays).await });
        }
    });
    let clock = Arc::new(NativeGatewayClockSource::new(
        GatewayCredentials {
            socket_path: driver.socket_path.clone(),
            credential_name: driver.credential_name.clone(),
            ..driver
        },
        GatewayBinding {
            scope: binding.scope.clone(),
            ..binding
        },
        f.definition.robot_ids[0],
    ));
    let mut proxied = driver;
    proxied.socket_path = proxy_path;
    let mut delivery = NativeMissionDriver::open(
        GatewayBinding {
            scope: binding.scope.clone(),
            ..binding
        },
        operator,
        proxied,
        f.actor(ProcessRole::Driver),
        source(f.driver, 2),
        journal,
    )
    .unwrap();
    let owner = Arc::new(Mutex::new(store));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (state, revokers) = MissionApiState::open(
        MissionApiConfig {
            origin: format!("http://{address}"),
            scope: binding.scope,
            sessions: vec![MissionSessionConfig {
                actor_id: f.worker,
                role: ProcessRole::Worker,
                generation: 1,
                bearer_token: TOKEN.into(),
                expires_at: Instant::now() + Duration::from_mins(1),
            }],
        },
        owner.clone(),
        clock,
    )
    .unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router(state)).await.unwrap();
    });
    let locked = Notify::new();
    let mission = f.definition.scope.mission_id;
    let (hold, http) = tokio::join!(
        async {
            let start = Instant::now();
            let mut after = 0;
            let mut holds = Vec::new();
            loop {
                let page = {
                    let mut guard = owner.lock().await;
                    let held = Instant::now();
                    if after == 0 {
                        locked.notify_one();
                    }
                    let page = delivery.poll_page(&mut guard, after).await.unwrap();
                    holds.push(held.elapsed().as_micros());
                    page
                };
                assert!(page.progress.dispatched.is_empty());
                let Some(next) = page.next_after_request_sequence else {
                    break;
                };
                assert!(next > after);
                after = next;
            }
            assert_eq!(holds.len(), 2);
            (start.elapsed(), holds)
        },
        async {
            locked.notified().await;
            let start = Instant::now();
            let response = tokio::time::timeout(Duration::from_secs(2), async {
            let mut client = TcpStream::connect(address).await.unwrap();
            client.write_all(format!("GET /v0/swarm/missions/{mission}/context?maxTasks=1&maxResponseBytes=7168 HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nAuthorization: Bearer {TOKEN}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            let mut bytes = String::new();
            client.read_to_string(&mut bytes).await.unwrap();
            bytes
        }).await;
            (start.elapsed(), response)
        }
    );
    std::fs::write(evidence.join("driver-http-latency.json"), serde_json::to_vec_pretty(&json!({"whole_poll_us":hold.0.as_micros(), "page_lock_hold_us":hold.1, "http_elapsed_us":http.0.as_micros(), "http_timeout":http.1.is_err(), "delayed_original_replies":delayed.load(Ordering::SeqCst), "injected_delay_ms":1200,"response_bytes_changed":false})).unwrap()).unwrap();
    for revoker in revokers {
        revoker.revoke();
    }
    server.abort();
    let _ = server.await;
    proxy.abort();
    let _ = proxy.await;
    drop(delivery);
    assert_eq!(delayed.load(Ordering::SeqCst), 2);
    let response = http
        .1
        .expect("actual HTTP owner read starved behind a whole native sweep");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let (_, body) = response.split_once("\r\n\r\n").unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).unwrap()["tasks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    Arc::try_unwrap(owner)
        .unwrap_or_else(|remaining| {
            panic!(
                "HTTP owner retained by {} callers",
                Arc::strong_count(&remaining)
            )
        })
        .into_inner()
}
