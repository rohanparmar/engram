#![forbid(unsafe_code)]

//! Minimal robot-local daemon lifecycle for the Engram Edge.
//!
//! The daemon owns one production-shaped [`engram_ledger::EdgeLedger`], serves
//! loopback-only read health endpoints, and checkpoints the ledger before a
//! graceful signal-driven exit. Later sync, query-cache, and policy-runtime
//! tasks remain explicitly unavailable rather than being simulated here.

use std::ffi::OsString;
use std::future::IntoFuture;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use engram_ledger::{EdgeLedger, WalCheckpointStatus};
use engram_version::BuildInfo;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::timeout;

const RECEIPT_SCHEMA_VERSION: u8 = 1;
const HEALTH_DRAIN_TIMEOUT: Duration = Duration::from_millis(500);
const READINESS_PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_READINESS_RESPONSE_BYTES: usize = 8 * 1024;
const METRICS: &str = "# HELP engram_edge_ready Whether the edge ledger is ready.\n\
# TYPE engram_edge_ready gauge\n\
engram_edge_ready 1\n\
# HELP engram_edge_hub_connected Whether the edge is connected to its hub.\n\
# TYPE engram_edge_hub_connected gauge\n\
engram_edge_hub_connected 0\n";

/// Fully validated daemon configuration.
pub struct Config {
    mode: Mode,
    json: bool,
}

enum Mode {
    Serve {
        ledger_path: PathBuf,
        health_bind: SocketAddr,
    },
    CheckReady(SocketAddr),
}

impl Config {
    /// Parses the strict `engramd` command-line contract.
    ///
    /// # Errors
    ///
    /// Returns [`DaemonError::InvalidConfig`] for invalid daemon-server inputs
    /// and [`DaemonError::ReadinessCheckFailed`] for an invalid probe command.
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, DaemonError> {
        let arguments: Vec<OsString> = arguments.into_iter().collect();
        if arguments
            .first()
            .is_some_and(|value| value == "--check-ready")
        {
            return Self::parse_readiness_probe(&arguments);
        }

        let mut arguments = arguments.into_iter();
        let mut ledger_path = None;
        let mut health_bind = None;
        let mut json = false;

        while let Some(argument) = arguments.next() {
            if argument == "--ledger-path" {
                if ledger_path.is_some() {
                    return Err(DaemonError::InvalidConfig);
                }
                ledger_path = Some(PathBuf::from(
                    arguments.next().ok_or(DaemonError::InvalidConfig)?,
                ));
            } else if argument == "--health-bind" {
                if health_bind.is_some() {
                    return Err(DaemonError::InvalidConfig);
                }
                let value = arguments.next().ok_or(DaemonError::InvalidConfig)?;
                let value = value.to_str().ok_or(DaemonError::InvalidConfig)?;
                let address = value
                    .parse::<SocketAddr>()
                    .map_err(|_| DaemonError::InvalidConfig)?;
                if !address.ip().is_loopback() {
                    return Err(DaemonError::InvalidConfig);
                }
                health_bind = Some(address);
            } else if argument == "--json" {
                if json {
                    return Err(DaemonError::InvalidConfig);
                }
                json = true;
            } else {
                return Err(DaemonError::InvalidConfig);
            }
        }

        let ledger_path = ledger_path.ok_or(DaemonError::InvalidConfig)?;
        if !ledger_path.is_absolute() || ledger_path.file_name().is_none() {
            return Err(DaemonError::InvalidConfig);
        }

        Ok(Self {
            mode: Mode::Serve {
                ledger_path,
                health_bind: health_bind.ok_or(DaemonError::InvalidConfig)?,
            },
            json,
        })
    }

    fn parse_readiness_probe(arguments: &[OsString]) -> Result<Self, DaemonError> {
        let json = match arguments {
            [_, _] => false,
            [_, _, flag] if flag == "--json" => true,
            _ => return Err(DaemonError::ReadinessCheckFailed),
        };
        let value = arguments
            .get(1)
            .and_then(|value| value.to_str())
            .ok_or(DaemonError::ReadinessCheckFailed)?;
        let address = value
            .parse::<SocketAddr>()
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        if !address.ip().is_loopback() {
            return Err(DaemonError::ReadinessCheckFailed);
        }
        Ok(Self {
            mode: Mode::CheckReady(address),
            json,
        })
    }
}

/// Stable, redacted daemon failure classes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DaemonError {
    /// Strict command-line validation failed.
    InvalidConfig,
    /// The loopback health listener could not bind.
    HealthBindFailed,
    /// The production-shaped local ledger could not open.
    LedgerOpenFailed,
    /// Installing or waiting on a shutdown signal failed.
    SignalFailed,
    /// The read-only HTTP listener failed after startup.
    HttpServerFailed,
    /// The passive checkpoint was blocked by another connection.
    CheckpointBusy,
    /// The passive checkpoint itself failed.
    CheckpointFailed,
    /// A stable receipt could not be written.
    OutputFailed,
    /// A readiness probe was invalid, unavailable, malformed, or not ready.
    ReadinessCheckFailed,
}

impl DaemonError {
    /// Stable machine-readable failure code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidConfig => "INVALID_CONFIG",
            Self::HealthBindFailed => "HEALTH_BIND_FAILED",
            Self::LedgerOpenFailed => "LEDGER_OPEN_FAILED",
            Self::SignalFailed => "SIGNAL_FAILED",
            Self::HttpServerFailed => "HTTP_SERVER_FAILED",
            Self::CheckpointBusy => "CHECKPOINT_BUSY",
            Self::CheckpointFailed => "CHECKPOINT_FAILED",
            Self::OutputFailed => "OUTPUT_FAILED",
            Self::ReadinessCheckFailed => "READINESS_CHECK_FAILED",
        }
    }
}

/// Runs the daemon until SIGINT or SIGTERM, then checkpoints the WAL.
///
/// # Errors
///
/// Returns a stable, redacted [`DaemonError`] when configuration, binding,
/// ledger open, serving, signal handling, checkpointing, or receipt output
/// fails.
pub async fn run(config: Config) -> Result<(), DaemonError> {
    match config.mode {
        Mode::Serve {
            ledger_path,
            health_bind,
        } => serve(ledger_path, health_bind, config.json).await,
        Mode::CheckReady(address) => check_ready(address, config.json).await,
    }
}

async fn serve(
    ledger_path: PathBuf,
    health_bind: SocketAddr,
    json: bool,
) -> Result<(), DaemonError> {
    let listener = TcpListener::bind(health_bind)
        .await
        .map_err(|_| DaemonError::HealthBindFailed)?;
    let actual_bind = listener
        .local_addr()
        .map_err(|_| DaemonError::HealthBindFailed)?;
    let ledger = EdgeLedger::open(ledger_path).map_err(|_| DaemonError::LedgerOpenFailed)?;

    let signal = shutdown_signal()?;
    let (begin_drain, drain_started) = oneshot::channel();
    let server = axum::serve(listener, health_router())
        .with_graceful_shutdown(async {
            let _ = drain_started.await;
        })
        .into_future();
    let mut server = Box::pin(server);
    let mut signal = Box::pin(signal);
    write_startup_receipt(actual_bind, json)?;

    let drain = tokio::select! {
        result = server.as_mut() => {
            let _ = result;
            Err(DaemonError::HttpServerFailed)
        }
        result = signal.as_mut() => {
            if let Err(error) = result {
                Err(error)
            } else {
                let _ = begin_drain.send(());
                match timeout(HEALTH_DRAIN_TIMEOUT, server.as_mut()).await {
                    Ok(Ok(())) => Ok(HealthDrain::Complete),
                    Ok(Err(_)) => Err(DaemonError::HttpServerFailed),
                    Err(_) => Ok(HealthDrain::TimedOut),
                }
            }
        }
    };
    drop(server);
    let checkpoint = ledger
        .checkpoint_passive()
        .map_err(|_| DaemonError::CheckpointFailed)
        .and_then(ensure_checkpoint_complete)?;
    write_shutdown_receipt(checkpoint, drain?, json)
}

async fn check_ready(address: SocketAddr, json: bool) -> Result<(), DaemonError> {
    timeout(READINESS_PROBE_TIMEOUT, async {
        let mut stream = tokio::net::TcpStream::connect(address)
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        stream
            .write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        let mut response = Vec::with_capacity(MAX_READINESS_RESPONSE_BYTES);
        stream
            .take(u64::try_from(MAX_READINESS_RESPONSE_BYTES + 1).expect("bounded limit fits u64"))
            .read_to_end(&mut response)
            .await
            .map_err(|_| DaemonError::ReadinessCheckFailed)?;
        validate_readiness_response(&response)
    })
    .await
    .map_err(|_| DaemonError::ReadinessCheckFailed)??;
    write_readiness_receipt(json)
}

fn validate_readiness_response(response: &[u8]) -> Result<(), DaemonError> {
    if response.len() > MAX_READINESS_RESPONSE_BYTES {
        return Err(DaemonError::ReadinessCheckFailed);
    }
    let separator = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(DaemonError::ReadinessCheckFailed)?;
    let (head, body_with_separator) = response.split_at(separator);
    let body = body_with_separator
        .get(4..)
        .ok_or(DaemonError::ReadinessCheckFailed)?;
    let head = std::str::from_utf8(head).map_err(|_| DaemonError::ReadinessCheckFailed)?;
    let mut lines = head.split("\r\n");
    let mut status = lines
        .next()
        .ok_or(DaemonError::ReadinessCheckFailed)?
        .split_ascii_whitespace();
    if !matches!(status.next(), Some("HTTP/1.0" | "HTTP/1.1"))
        || status.next() != Some("200")
        || status.next().is_none()
    {
        return Err(DaemonError::ReadinessCheckFailed);
    }

    let mut content_length = None;
    let mut json_content_type = false;
    for line in lines {
        let (name, value) = line
            .split_once(':')
            .ok_or(DaemonError::ReadinessCheckFailed)?;
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            if content_length.is_some() {
                return Err(DaemonError::ReadinessCheckFailed);
            }
            content_length = Some(
                value
                    .parse::<usize>()
                    .map_err(|_| DaemonError::ReadinessCheckFailed)?,
            );
        } else if name.eq_ignore_ascii_case("content-type") {
            if json_content_type
                || !value
                    .split(';')
                    .next()
                    .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
            {
                return Err(DaemonError::ReadinessCheckFailed);
            }
            json_content_type = true;
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(DaemonError::ReadinessCheckFailed);
        }
    }
    if content_length != Some(body.len()) || !json_content_type {
        return Err(DaemonError::ReadinessCheckFailed);
    }

    let receipt: ReadyProbeResponse =
        serde_json::from_slice(body).map_err(|_| DaemonError::ReadinessCheckFailed)?;
    if receipt.schema_version != RECEIPT_SCHEMA_VERSION
        || receipt.status != "OFFLINE_READY"
        || receipt.ledger != "READY"
        || receipt.hub != "DISCONNECTED"
    {
        return Err(DaemonError::ReadinessCheckFailed);
    }
    Ok(())
}

/// Writes one redacted failure receipt to stderr.
pub fn write_failure_receipt(error: DaemonError, json: bool) {
    let mut stderr = io::stderr().lock();
    if json {
        let _ = writeln!(
            stderr,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_failed\",\"code\":\"{}\"}}",
            error.code()
        );
    } else {
        let _ = writeln!(stderr, "event=engramd_failed code={}", error.code());
    }
}

fn health_router() -> Router {
    Router::new()
        .route("/live", get(live))
        .route("/ready", get(ready))
        .route("/health", get(health))
        .route("/metrics", get(metrics))
        .route("/version", get(version))
}

async fn live() -> Json<LiveResponse> {
    Json(LiveResponse {
        schema_version: RECEIPT_SCHEMA_VERSION,
        status: "LIVE",
    })
}

async fn ready() -> Json<ReadyResponse> {
    Json(ReadyResponse {
        schema_version: RECEIPT_SCHEMA_VERSION,
        status: "OFFLINE_READY",
        ledger: "READY",
        hub: "DISCONNECTED",
    })
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        schema_version: RECEIPT_SCHEMA_VERSION,
        status: "OFFLINE_READY",
        degraded_mode: "OFFLINE_READY",
        components: ComponentStates {
            ledger: "READY",
            hub: "DISCONNECTED",
            sync_client: "UNAVAILABLE",
            query_cache: "UNAVAILABLE",
            policy_runtime: "UNAVAILABLE",
        },
        version: version_value(),
    })
}

async fn metrics() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        METRICS,
    )
}

async fn version() -> Json<serde_json::Value> {
    Json(version_value())
}

fn version_value() -> serde_json::Value {
    serde_json::from_str(&BuildInfo::current().to_json()).expect("engram-version emits valid JSON")
}

#[cfg(unix)]
fn shutdown_signal(
) -> Result<impl std::future::Future<Output = Result<(), DaemonError>>, DaemonError> {
    use tokio::signal::unix::{signal, SignalKind};

    let mut interrupt = signal(SignalKind::interrupt()).map_err(|_| DaemonError::SignalFailed)?;
    let mut terminate = signal(SignalKind::terminate()).map_err(|_| DaemonError::SignalFailed)?;
    Ok(async move {
        let received = tokio::select! {
            received = interrupt.recv() => received,
            received = terminate.recv() => received,
        };
        received.ok_or(DaemonError::SignalFailed)
    })
}

#[cfg(not(unix))]
fn shutdown_signal(
) -> Result<impl std::future::Future<Output = Result<(), DaemonError>>, DaemonError> {
    Ok(async {
        tokio::signal::ctrl_c()
            .await
            .map_err(|_| DaemonError::SignalFailed)
    })
}

fn ensure_checkpoint_complete(
    checkpoint: WalCheckpointStatus,
) -> Result<WalCheckpointStatus, DaemonError> {
    if checkpoint.busy || checkpoint.checkpointed_frames < checkpoint.log_frames {
        Err(DaemonError::CheckpointBusy)
    } else {
        Ok(checkpoint)
    }
}

fn write_startup_receipt(health_bind: SocketAddr, json: bool) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_started\",\"state\":\"OFFLINE_READY\",\"hub\":\"DISCONNECTED\",\"ledger\":\"READY\",\"health_bind\":\"{health_bind}\"}}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_started state=OFFLINE_READY hub=DISCONNECTED ledger=READY health_bind={health_bind}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

fn write_shutdown_receipt(
    checkpoint: WalCheckpointStatus,
    drain: HealthDrain,
    json: bool,
) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_stopped\",\"state\":\"STOPPED\",\"health_drain\":\"{}\",\"checkpoint\":{{\"mode\":\"PASSIVE\",\"busy\":false,\"log_frames\":{},\"checkpointed_frames\":{}}}}}",
            drain.as_str(),
            checkpoint.log_frames, checkpoint.checkpointed_frames
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_stopped state=STOPPED health_drain={} checkpoint_mode=PASSIVE checkpoint_busy=false log_frames={} checkpointed_frames={}",
            drain.as_str(),
            checkpoint.log_frames, checkpoint.checkpointed_frames
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

fn write_readiness_receipt(json: bool) -> Result<(), DaemonError> {
    let mut stdout = io::stdout().lock();
    if json {
        writeln!(
            stdout,
            "{{\"schema_version\":{RECEIPT_SCHEMA_VERSION},\"event\":\"engramd_readiness_checked\",\"status\":\"OFFLINE_READY\",\"ledger\":\"READY\",\"hub\":\"DISCONNECTED\"}}"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    } else {
        writeln!(
            stdout,
            "event=engramd_readiness_checked status=OFFLINE_READY ledger=READY hub=DISCONNECTED"
        )
        .map_err(|_| DaemonError::OutputFailed)?;
    }
    stdout.flush().map_err(|_| DaemonError::OutputFailed)
}

#[derive(Serialize)]
struct LiveResponse {
    schema_version: u8,
    status: &'static str,
}

#[derive(Serialize)]
struct ReadyResponse {
    schema_version: u8,
    status: &'static str,
    ledger: &'static str,
    hub: &'static str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadyProbeResponse {
    schema_version: u8,
    status: String,
    ledger: String,
    hub: String,
}

#[derive(Serialize)]
struct HealthResponse {
    schema_version: u8,
    status: &'static str,
    degraded_mode: &'static str,
    components: ComponentStates,
    version: serde_json::Value,
}

#[derive(Clone, Copy)]
enum HealthDrain {
    Complete,
    TimedOut,
}

impl HealthDrain {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "COMPLETE",
            Self::TimedOut => "TIMED_OUT",
        }
    }
}

#[derive(Serialize)]
struct ComponentStates {
    ledger: &'static str,
    hub: &'static str,
    sync_client: &'static str,
    query_cache: &'static str,
    policy_runtime: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    #[test]
    fn strict_config_accepts_only_absolute_ledger_and_loopback_listener() {
        assert!(Config::parse(args(&[
            "--ledger-path",
            "/var/lib/engram/edge.sqlite3",
            "--health-bind",
            "[::1]:8080",
            "--json",
        ]))
        .is_ok());
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "relative.sqlite3",
                "--health-bind",
                "127.0.0.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--health-bind",
                "192.0.2.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--health-bind",
                "localhost:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&[
                "--ledger-path",
                "/var/lib/engram/edge.sqlite3",
                "--ledger-path",
                "/var/lib/engram/other.sqlite3",
                "--health-bind",
                "127.0.0.1:8080",
            ]))
            .err(),
            Some(DaemonError::InvalidConfig)
        );
        assert_eq!(
            Config::parse(args(&["--unknown"])).err(),
            Some(DaemonError::InvalidConfig)
        );
    }

    #[test]
    fn incomplete_checkpoint_fails_closed() {
        assert_eq!(
            ensure_checkpoint_complete(WalCheckpointStatus {
                busy: true,
                log_frames: 2,
                checkpointed_frames: 1,
            }),
            Err(DaemonError::CheckpointBusy)
        );
        assert_eq!(
            ensure_checkpoint_complete(WalCheckpointStatus {
                busy: false,
                log_frames: 2,
                checkpointed_frames: 1,
            }),
            Err(DaemonError::CheckpointBusy)
        );
        assert_eq!(DaemonError::CheckpointBusy.code(), "CHECKPOINT_BUSY");
    }

    #[test]
    fn readiness_response_requires_one_complete_exact_json_document() {
        let valid = b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 83\r\n\r\n{\"schema_version\":1,\"status\":\"OFFLINE_READY\",\"ledger\":\"READY\",\"hub\":\"DISCONNECTED\"}";
        assert_eq!(validate_readiness_response(valid), Ok(()));

        let extra_field = b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 99\r\n\r\n{\"schema_version\":1,\"status\":\"OFFLINE_READY\",\"ledger\":\"READY\",\"hub\":\"DISCONNECTED\",\"admin\":\"READY\"}";
        assert_eq!(
            validate_readiness_response(extra_field),
            Err(DaemonError::ReadinessCheckFailed)
        );
        assert_eq!(
            validate_readiness_response(&vec![b'x'; MAX_READINESS_RESPONSE_BYTES + 1]),
            Err(DaemonError::ReadinessCheckFailed)
        );
    }
}
