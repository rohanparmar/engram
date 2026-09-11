//! Real TCP/current owner plus fresh public CLI processes; no recorded responses.
use super::*;
use axum::body::to_bytes;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};

pub(super) struct Server {
    base: String,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
    pub(super) async fn start(inspector: Arc<PostgresInspectorData>) -> Self {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = crate::inspector::router(
            crate::inspector::InspectorHttpState::enabled(http::CAPABILITY, inspector).unwrap(),
        );
        let task = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { base, task }
    }

    pub(super) async fn check_success(&self, import: Uuid, inspector: Arc<PostgresInspectorData>) {
        let response = http::read(inspector, import).await;
        assert_eq!(response.status(), 200);
        let bytes = to_bytes(response.into_body(), 1_048_576).await.unwrap();
        let mut expected: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        expected.as_object_mut().unwrap().remove("checked_at");
        normalize_geometry_numbers(&mut expected);
        for _ in 0..2 {
            let (success, stdout, stderr) = self.invoke(import).await;
            assert!(
                success,
                "fresh CLI must read the genuinely configured owner"
            );
            assert!(stderr.is_empty());
            let mut actual: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
            let time = actual
                .as_object_mut()
                .unwrap()
                .remove("checked_at")
                .unwrap();
            assert!(time["seconds"].is_string() && time["nanos"].is_u64());
            assert!(
                chrono::DateTime::parse_from_rfc3339(time["rfc3339"].as_str().unwrap()).is_ok()
            );
            normalize_geometry_numbers(&mut actual);
            assert_eq!(
                actual, expected,
                "fresh process preserves the entire retained explanation"
            );
        }
    }

    pub(super) async fn check_denied(&self, import: Uuid) {
        let (success, stdout, stderr) = self.invoke(import).await;
        assert!(!success);
        assert!(stdout.is_empty());
        assert_eq!(stderr, b"{\"error\":{\"code\":\"READ_UNAVAILABLE\"}}\n");
    }

    async fn invoke(&self, import: Uuid) -> (bool, Vec<u8>, Vec<u8>) {
        let base = self.base.clone();
        tokio::task::spawn_blocking(move || run(&base, import))
            .await
            .unwrap()
    }

    pub(super) async fn finish(mut self) {
        self.task.abort();
        let result = (&mut self.task).await;
        assert!(result.unwrap_err().is_cancelled());
    }
}

struct OwnedChild(Child);
impl Drop for OwnedChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn bounded_output(reader: impl Read, limit: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes).unwrap();
    assert!(
        u64::try_from(bytes.len()).unwrap() <= limit,
        "CLI output exceeded its bound"
    );
    assert!(
        !bytes
            .windows(http::CAPABILITY.len())
            .any(|value| value == http::CAPABILITY.as_bytes()),
        "CLI must not disclose its capability"
    );
    bytes
}

fn run(base: &str, import: Uuid) -> (bool, Vec<u8>, Vec<u8>) {
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../sdk/typescript/native-source/cli.mjs");
    let mut child = OwnedChild(
        Command::new("node")
            .arg(script)
            .args([
                "measurements",
                "--api",
                base,
                "--import",
                &import.to_string(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut input = child.0.stdin.take().unwrap();
    input.write_all(http::CAPABILITY.as_bytes()).unwrap();
    drop(input);
    let stdout = child.0.stdout.take().unwrap();
    let stderr = child.0.stderr.take().unwrap();
    let output = std::thread::spawn(move || bounded_output(stdout, 1_048_577));
    let errors = std::thread::spawn(move || bounded_output(stderr, 4096));
    let deadline = std::time::Instant::now() + Duration::from_secs(45);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            child.0.kill().unwrap();
            child.0.wait().unwrap();
            let _ = output.join();
            let _ = errors.join();
            panic!("fresh CLI exceeded its bounded deadline");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    (
        status.success(),
        output.join().unwrap(),
        errors.join().unwrap(),
    )
}

// serde_json distinguishes integer1 from float1.0; Node stringifies both as1.
// Normalize only contract-defined f64 geometry/error fields. Exact decimal strings,
// ordinals, IDs, hashes, object keys and all other fields remain strictly compared.
fn normalize_geometry_numbers(report: &mut serde_json::Value) {
    for source in report["measurement_sources"].as_array_mut().unwrap() {
        for field in ["subject_error_bound_m", "reference_error_bound_m"] {
            if let Some(value) = source[field].as_f64() {
                source[field] = serde_json::json!(value);
            }
        }
        for field in ["subject_bounds", "reference_bounds"] {
            if let Some(bounds) = source[field].as_object_mut() {
                for axis in ["x", "y", "z"] {
                    for end in ["min", "max"] {
                        let key = format!("{end}_{axis}_m");
                        let value = bounds[&key].as_f64().unwrap();
                        bounds.insert(key, serde_json::json!(value));
                    }
                }
            }
        }
    }
}
