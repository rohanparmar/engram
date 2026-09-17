//! Actual TCP and `PostgreSQL` fixtures; no operative policy or LIVE execution.

#[path = "../execution_owner/fixture.rs"]
#[allow(
    dead_code,
    reason = "shared original owner fixture also serves native execution tests"
)]
mod fixture;

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use engram_core::demo::{ProcessRole, Scope};
use engram_core::event::EventSchemaRegistration;
use engram_hub::mission::{
    execution_schema_registrations, mission_schema_registration, GatewaySession,
};
use engram_inspector_api::swarm::mission::{
    router, GatewayClockFuture, GatewayClockSample, GatewayClockSource, MissionApiConfig,
    MissionApiState, MissionSessionConfig, MissionSessionRevoker,
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

const SUPERVISOR_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const WORKER_TOKEN: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

static REGISTRY: LazyLock<Vec<EventSchemaRegistration<'static>>> = LazyLock::new(|| {
    let mut registry = vec![mission_schema_registration()];
    registry.extend(execution_schema_registrations());
    registry.push(engram_core::event::action_outcome_schema_registration());
    registry
});

#[derive(Clone, Copy)]
enum ClockMode {
    Fresh,
    Stale,
    Unavailable,
    Pending,
    SafetyStopped,
}

// External clock seam fixture only. Actual authenticated native status is a
// separate integration gate; this fixture never claims that a world is running.
struct FixtureClock {
    boot: uuid::Uuid,
    mode: ClockMode,
    calls: AtomicUsize,
}
impl GatewayClockSource for FixtureClock {
    fn sample(&self) -> GatewayClockFuture<'_> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Box::pin(async {
            if matches!(self.mode, ClockMode::Pending) {
                std::future::pending::<()>().await;
            }
            if matches!(self.mode, ClockMode::Unavailable) {
                return Err(MissionError::Database);
            }
            Ok(GatewayClockSample {
                session: GatewaySession::from_authenticated_driver(
                    self.boot,
                    1,
                    100,
                    0,
                    matches!(self.mode, ClockMode::SafetyStopped),
                )?,
                sampled_at: if matches!(self.mode, ClockMode::Stale) {
                    Instant::now().checked_sub(Duration::from_secs(1)).unwrap()
                } else {
                    Instant::now()
                },
            })
        })
    }
}

struct Server {
    address: SocketAddr,
    origin: String,
    fixture: fixture::Fixture,
    clock: Arc<FixtureClock>,
    task: JoinHandle<()>,
    revokers: Vec<MissionSessionRevoker>,
}

impl Server {
    async fn open() -> Self {
        Self::open_with(ClockMode::Fresh, Duration::from_mins(1)).await
    }

    async fn open_with(mode: ClockMode, lifetime: Duration) -> Self {
        Self::from_fixture(fixture::Fixture::new(), mode, lifetime, None).await
    }

    async fn from_fixture(
        f: fixture::Fixture,
        mode: ClockMode,
        lifetime: Duration,
        configured_run: Option<uuid::Uuid>,
    ) -> Self {
        let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
        f.setup(&admin).await;
        let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
        let mut profile = f.execution_profile(&url).await;
        if f.definition.tasks.len() > 1 {
            use sha2::Digest as _;
            let original = profile.skills[0].clone();
            profile.skills = f
                .definition
                .tasks
                .iter()
                .map(|task| {
                    let mut binding = original.clone();
                    binding.task_name.clone_from(&task.task_name);
                    binding.binding_sha256.clear();
                    binding.binding_sha256 = sha2::Sha256::digest(binding.encode_to_vec()).to_vec();
                    binding
                })
                .collect();
        }
        let mut owner = f.open(&url, &REGISTRY).await;
        owner
            .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
            .await
            .unwrap();
        owner
            .configure_execution(
                &f.actor(ProcessRole::Operator),
                f.definition.scope.mission_id,
                &profile,
                "profile",
            )
            .await
            .unwrap();
        f.configure_cedar(&mut owner, &profile).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let origin = format!("http://{address}");
        let s = &f.definition.scope;
        let config = MissionApiConfig {
            origin: origin.clone(),
            scope: Scope {
                tenant_id: s.tenant_id.as_bytes().to_vec(),
                site_id: s.site_id.as_bytes().to_vec(),
                mission_id: s.mission_id.as_bytes().to_vec(),
                run_id: configured_run.unwrap_or(s.run_id).as_bytes().to_vec(),
                purpose: s.purpose.clone(),
            },
            sessions: [
                (
                    f.definition.supervisor_actor_id,
                    ProcessRole::Supervisor,
                    SUPERVISOR_TOKEN,
                ),
                (f.worker, ProcessRole::Worker, WORKER_TOKEN),
            ]
            .into_iter()
            .map(|(actor_id, role, token)| MissionSessionConfig {
                actor_id,
                role,
                generation: 1,
                bearer_token: token.into(),
                expires_at: Instant::now() + lifetime,
            })
            .collect(),
        };
        let clock = Arc::new(FixtureClock {
            boot: f.boot,
            mode,
            calls: AtomicUsize::new(0),
        });
        let (state, revokers) =
            MissionApiState::open(config, Arc::new(Mutex::new(owner)), clock.clone()).unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, router(state)).await.unwrap();
        });
        Self {
            address,
            origin,
            fixture: f,
            clock,
            task,
            revokers,
        }
    }

    fn assignment(&self, key: &str) -> Value {
        let encode = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        let robot = self.fixture.definition.robot_ids[0];
        json!({
            "schemaVersion": "engram.swarm-demo/intent.v1",
            "missionId": encode(self.fixture.definition.scope.mission_id.as_bytes()),
            "idempotencyKey": key,
            "expectedRevisions": [
                {"aggregate":"task.park-first", "revision":"1"},
                {"aggregate":format!("robot.{robot}"), "revision":"1"}
            ],
            "assignment": {"taskName":"park-first", "robotId":encode(robot.as_bytes())}
        })
    }

    fn skill(&self, key: &str) -> Value {
        let mut intent = self.assignment(key);
        let assignment = intent
            .as_object_mut()
            .unwrap()
            .remove("assignment")
            .unwrap();
        intent["skill"] = json!({"taskName":assignment["taskName"], "robotId":assignment["robotId"], "request":{"park":{"parkingZone":"work-c1"}}});
        for revision in intent["expectedRevisions"].as_array_mut().unwrap() {
            revision["revision"] = json!("2");
        }
        intent
    }

    fn post_request(&self, operation: &str, body: &str, token: &str, key: &str) -> String {
        format!(
            "POST /v0/swarm/missions/{}/{operation} HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nAuthorization: Bearer {token}\r\nIdempotency-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.fixture.definition.scope.mission_id, self.address, self.origin, body.len(),
        )
    }

    async fn post(&self, body: String, token: &str, key: &str) -> (u16, Value) {
        self.post_operation("assignments:request", body, token, key)
            .await
    }

    async fn post_operation(
        &self,
        operation: &str,
        body: String,
        token: &str,
        key: &str,
    ) -> (u16, Value) {
        let request = self.post_request(operation, &body, token, key);
        self.exchange(request).await
    }

    async fn get(&self, operation: &str, query: &str, token: &str) -> (u16, Value) {
        let query = if query.is_empty() {
            String::new()
        } else {
            format!("?{query}")
        };
        self.exchange(format!(
            "GET /v0/swarm/missions/{}/{operation}{query} HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n",
            self.fixture.definition.scope.mission_id, self.address, self.origin,
        )).await
    }

    async fn exchange(&self, request: String) -> (u16, Value) {
        let address = self.address;
        tokio::task::spawn_blocking(move || {
            let mut stream =
                std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            let (headers, body) = response.split_once("\r\n\r\n").unwrap();
            let headers_lower = headers.to_ascii_lowercase();
            assert!(
                headers_lower.contains("\r\ncontent-type: application/json\r\n"),
                "{headers}"
            );
            assert!(!headers_lower.contains("transfer-encoding"), "{headers}");
            let length = headers_lower
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse::<usize>()
                .unwrap();
            assert_eq!(length, body.len());
            assert!(
                headers_lower.contains("cache-control: no-store"),
                "{headers}"
            );
            assert!(
                !headers_lower.contains("access-control-allow-origin"),
                "{headers}"
            );
            let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
            (status, serde_json::from_str(body).unwrap_or(Value::Null))
        })
        .await
        .unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn canonical_assignment_reaches_owner_and_retry_keeps_original_receipt() {
    let server = Server::open().await;
    let body = server.assignment("assign-tcp").to_string();
    let (status, receipt) = server
        .post(body.clone(), SUPERVISOR_TOKEN, "assign-tcp")
        .await;
    assert_eq!(status, 202, "{receipt}");
    assert_eq!(receipt["idempotencyKey"], "assign-tcp");
    assert!(receipt.get("error").is_none());
    assert_eq!(receipt["revisions"].as_array().unwrap().len(), 2);
    assert!(receipt["revisions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["revision"] == "2"));
    let (status, retry) = server.post(body, SUPERVISOR_TOKEN, "assign-tcp").await;
    assert_eq!(status, 202, "{retry}");
    assert_eq!(retry, receipt);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn cooperative_route_cannot_dispatch_a_skill_or_impersonate_supervisor() {
    let server = Server::open().await;
    let key = "consent-route";
    let body = server.skill(key).to_string();
    let (status, _) = server
        .post_operation("cooperative:consent", body.clone(), WORKER_TOKEN, key)
        .await;
    assert_eq!(status, 400);
    let (status, _) = server
        .post_operation("cooperative:consent", body, SUPERVISOR_TOKEN, key)
        .await;
    assert_eq!(status, 403);
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 0);
}

async fn assert_wrong_run_post_refused(role: ProcessRole) {
    let server = Server::from_fixture(
        fixture::Fixture::new(),
        ClockMode::Fresh,
        Duration::from_mins(1),
        Some(uuid::Uuid::now_v7()),
    )
    .await;
    let f = &server.fixture;
    let mut owner = f
        .open(&std::env::var("ENGRAM_SWARM_TEST_URL").unwrap(), &REGISTRY)
        .await;
    let supervisor = f.actor(ProcessRole::Supervisor);
    let worker = role == ProcessRole::Worker;
    if worker {
        owner
            .assign(&supervisor, &f.intent("prepare-wrong-run", true))
            .await
            .unwrap();
    }
    let before = owner
        .read(&supervisor, f.definition.scope.mission_id)
        .await
        .unwrap();
    let key = "wrong-run";
    let (operation, token, intent) = if worker {
        ("skills:request", WORKER_TOKEN, server.skill(key))
    } else {
        (
            "assignments:request",
            SUPERVISOR_TOKEN,
            server.assignment(key),
        )
    };
    let (status, error) = server
        .post_operation(operation, intent.to_string(), token, key)
        .await;
    let after = owner
        .read(&supervisor, f.definition.scope.mission_id)
        .await
        .unwrap();
    let result = owner
        .read_result(
            &f.actor(role),
            &engram_core::demo::MissionResultRequest {
                mission_id: f.definition.scope.mission_id.as_bytes().to_vec(),
                selector: Some(
                    engram_core::demo::mission_result_request::Selector::IdempotencyKey(key.into()),
                ),
                max_response_bytes: 8192,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let clock_calls = server.clock.calls.load(Ordering::Relaxed);
    eprintln!(
        "{}",
        json!({"case":"wrong-run", "role":role.as_str_name(), "status":status,
            "before_sequence":before.mission_sequence, "after_sequence":after.mission_sequence,
            "receipt_found":result.found, "clock_calls":clock_calls})
    );
    assert_eq!(status, 403, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_SCOPE_DENIED");
    assert_eq!(after, before);
    assert!(!result.found);
    assert_eq!(clock_calls, 0);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn wrong_run_assignment_cannot_admit_a_receipt_or_change_mission_state() {
    Box::pin(assert_wrong_run_post_refused(ProcessRole::Supervisor)).await;
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn wrong_run_skill_cannot_sample_clock_or_admit_execution() {
    Box::pin(assert_wrong_run_post_refused(ProcessRole::Worker)).await;
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn duplicate_identity_is_rejected_before_assignment() {
    let server = Server::open().await;
    let body = server.assignment("strict-input").to_string();
    let duplicate = format!(
        "{{\"idempotencyKey\":\"untrusted-first-key\",{}",
        &body[1..]
    );
    let (status, error) = server
        .post(duplicate, SUPERVISOR_TOKEN, "strict-input")
        .await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_INVALID_ARGUMENT");
    let (status, receipt) = server.post(body, SUPERVISOR_TOKEN, "strict-input").await;
    assert_eq!(status, 202, "{receipt}");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn canonical_json_refuses_protojson_coercions_and_hidden_authority() {
    let server = Server::open().await;
    let valid = server.assignment("strict-shapes");
    let mut cases = Vec::new();
    for revision in [
        json!(1),
        json!("01"),
        json!("+1"),
        json!("1e0"),
        json!("18446744073709551616"),
    ] {
        let mut value = valid.clone();
        value["expectedRevisions"][0]["revision"] = revision;
        cases.push(value.to_string());
    }
    let mut alias = valid.clone();
    alias.as_object_mut().unwrap().remove("idempotencyKey");
    alias["idempotency_key"] = json!("strict-shapes");
    cases.push(alias.to_string());
    let mut unpadded = valid.clone();
    unpadded["missionId"] = json!(valid["missionId"].as_str().unwrap().trim_end_matches('='));
    cases.push(unpadded.to_string());
    let mut null_operation = valid.clone();
    null_operation["cancel"] = Value::Null;
    cases.push(null_operation.to_string());
    let mut authority = valid.clone();
    authority["assignment"]["actorId"] = json!("untrusted-principal");
    cases.push(authority.to_string());
    cases.push(format!(
        "{{\"idempotency\\u004bey\":\"first-key\",{}",
        &valid.to_string()[1..]
    ));
    for body in cases {
        let (status, error) = server
            .post(body.clone(), SUPERVISOR_TOKEN, "strict-shapes")
            .await;
        assert_eq!(status, 400, "body={body}; response={error}");
        assert_eq!(error["code"], "ERROR_CODE_INVALID_ARGUMENT");
    }
    let (status, receipt) = server
        .post(valid.to_string(), SUPERVISOR_TOKEN, "strict-shapes")
        .await;
    assert_eq!(status, 202, "{receipt}");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn full_width_decimal_revision_reaches_owner_without_numeric_rounding() {
    let server = Server::open().await;
    for (key, revision) in [
        ("above-f64", "9007199254740993"),
        ("maximum-u64", "18446744073709551615"),
    ] {
        let mut value = server.assignment(key);
        value["expectedRevisions"][0]["revision"] = json!(revision);
        let (status, error) = server.post(value.to_string(), SUPERVISOR_TOKEN, key).await;
        assert_eq!(status, 409, "{error}");
        assert_eq!(error["code"], "ERROR_CODE_STALE_REVISION");
    }
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn skill_request_uses_fresh_clock_and_returns_pending_original_execution() {
    let server = Server::open().await;
    let (status, receipt) = server
        .post(
            server.assignment("assign-skill").to_string(),
            SUPERVISOR_TOKEN,
            "assign-skill",
        )
        .await;
    assert_eq!(status, 202, "{receipt}");
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 0);
    let intent = server.skill("skill-tcp");
    let (status, receipt) = server
        .post_operation(
            "skills:request",
            intent.to_string(),
            WORKER_TOKEN,
            "skill-tcp",
        )
        .await;
    assert_eq!(status, 202, "{receipt}");
    assert!(receipt["executionId"]
        .as_str()
        .is_some_and(|id| !id.is_empty()));
    assert!(receipt["decisionId"]
        .as_str()
        .is_some_and(|id| !id.is_empty()));
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 1);
    assert!(receipt.get("passed").is_none());
    let (status, retry) = server
        .post_operation(
            "skills:request",
            intent.to_string(),
            WORKER_TOKEN,
            "skill-tcp",
        )
        .await;
    assert_eq!(status, 202, "{retry}");
    assert_eq!(retry, receipt);
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn bearer_identity_isolated_from_browser_cookie_headers_and_foreign_scope() {
    let server = Server::open().await;
    let body = server.assignment("auth-check").to_string();
    let valid = server.post_request("assignments:request", &body, SUPERVISOR_TOKEN, "auth-check");
    let denied = [
        valid.replace(SUPERVISOR_TOKEN, WORKER_TOKEN),
        valid.replace(&format!("Host: {}", server.address), "Host: localhost:1234"),
        valid.replace(&format!("Origin: {}\r\n", server.origin), ""),
        valid.replace(
            &format!("Origin: {}", server.origin),
            "Origin: http://evil.invalid",
        ),
        valid.replace(&format!("Authorization: Bearer {SUPERVISOR_TOKEN}\r\n"), ""),
        valid.replace(
            "Connection: close",
            &format!("Authorization: Bearer {SUPERVISOR_TOKEN}\r\nConnection: close"),
        ),
        valid.replace(
            "Connection: close",
            &format!("Cookie: engram_swarm_presentation={SUPERVISOR_TOKEN}\r\nConnection: close"),
        ),
        valid.replace(
            "Connection: close",
            "X-Engram-Role: SUPERVISOR\r\nConnection: close",
        ),
        valid.replace(
            "Connection: close",
            "Sec-Fetch-Site: cross-site\r\nConnection: close",
        ),
        valid.replace(
            "Connection: close",
            &format!("Origin: {}\r\nConnection: close", server.origin),
        ),
        valid.replacen(
            &server.fixture.definition.scope.mission_id.to_string(),
            &uuid::Uuid::now_v7().to_string(),
            1,
        ),
    ];
    for request in denied {
        let (status, error) = server.exchange(request).await;
        assert_eq!(status, 403, "{error}");
        assert_eq!(error["code"], "ERROR_CODE_SCOPE_DENIED");
    }
    let (status, receipt) = server.exchange(valid).await;
    assert_eq!(status, 202, "{receipt}");
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 0);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn unavailable_or_precomputed_clock_refuses_skill_before_owner_commit() {
    for mode in [ClockMode::Unavailable, ClockMode::Stale] {
        let server = Server::open_with(mode, Duration::from_mins(1)).await;
        let (status, _) = server
            .post(
                server.assignment("assign-clock").to_string(),
                SUPERVISOR_TOKEN,
                "assign-clock",
            )
            .await;
        assert_eq!(status, 202);
        let (status, error) = server
            .post_operation(
                "skills:request",
                server.skill("bad-clock").to_string(),
                WORKER_TOKEN,
                "bad-clock",
            )
            .await;
        assert_eq!(status, 503, "{error}");
        assert_eq!(error["code"], "ERROR_CODE_DEPENDENCY_FAILED");
        assert_eq!(server.clock.calls.load(Ordering::Relaxed), 1);
    }
}

fn pending_body(server: &Server) -> (tokio::sync::oneshot::Receiver<()>, JoinHandle<String>) {
    let request = server.post_request(
        "assignments:request",
        &server.assignment("pending-body").to_string(),
        SUPERVISOR_TOKEN,
        "pending-body",
    );
    let headers = request.split_once("\r\n\r\n").unwrap().0.replace(
        "Connection: close",
        "Expect: 100-continue\r\nConnection: close",
    );
    let address = server.address;
    let (ready, waiting) = tokio::sync::oneshot::channel();
    let task = tokio::task::spawn_blocking(move || {
        let mut stream =
            std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(7)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .write_all(format!("{headers}\r\n\r\n").as_bytes())
            .unwrap();
        let mut interim = Vec::new();
        while !interim.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            interim.push(byte[0]);
        }
        assert_eq!(
            String::from_utf8(interim).unwrap(),
            "HTTP/1.1 100 Continue\r\n\r\n"
        );
        ready.send(()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    });
    (waiting, task)
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn revocation_cuts_an_authenticated_inflight_body_read() {
    let server = Server::open().await;
    let (ready, response) = pending_body(&server);
    ready.await.unwrap();
    server.revokers[0].revoke();
    let response = response.await.unwrap();
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(response.contains("ERROR_CODE_SCOPE_DENIED"));
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn absolute_expiry_cuts_an_authenticated_inflight_body_read() {
    let server = Server::open_with(ClockMode::Fresh, Duration::from_millis(600)).await;
    let (ready, response) = pending_body(&server);
    ready.await.unwrap();
    let response = response.await.unwrap();
    assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    assert!(response.contains("ERROR_CODE_SCOPE_DENIED"));
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn context_is_current_owner_projection_scoped_to_the_authenticated_binding() {
    let server = Server::open().await;
    let (status, context) = server
        .get("context", "maxResponseBytes=8192", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{context}");
    assert_eq!(context["schemaVersion"], "engram.swarm-demo/context.v1");
    assert_eq!(context["coordinatorGeneration"], "1");
    assert_eq!(context["evidenceClass"], "SIMULATED");
    assert_eq!(context["tasks"][0]["taskName"], "park-first");
    assert_eq!(context["tasks"][0]["state"], "TASK_STATE_READY");
    assert_eq!(
        context["tasks"][0]["skills"][0]["request"]["park"]["parkingZone"],
        "work-c1"
    );
    for field in [
        "policy",
        "lease",
        "gatewayBootId",
        "targetPose",
        "actorId",
        "driverActorId",
    ] {
        assert!(!context.to_string().contains(field), "{field}");
    }
    let (status, worker_before) = server.get("context", "", WORKER_TOKEN).await;
    assert_eq!(status, 200, "{worker_before}");
    assert!(worker_before
        .get("tasks")
        .is_none_or(|tasks| tasks.as_array().unwrap().is_empty()));
    let (status, _) = server
        .post(
            server.assignment("context-assignment").to_string(),
            SUPERVISOR_TOKEN,
            "context-assignment",
        )
        .await;
    assert_eq!(status, 202);
    let (status, worker_after) = server.get("context", "", WORKER_TOKEN).await;
    assert_eq!(status, 200, "{worker_after}");
    assert_eq!(worker_after["tasks"][0]["taskName"], "park-first");
    assert_eq!(worker_after["tasks"][0]["taskRevision"], "2");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn recovery_returns_original_own_key_and_pending_history_without_new_execution() {
    let server = Server::open().await;
    let (status, missing) = server
        .get(
            "results",
            "idempotencyKey=lost-skill&maxResponseBytes=8192",
            WORKER_TOKEN,
        )
        .await;
    assert_eq!(status, 200, "{missing}");
    assert_eq!(missing["found"], false);
    assert!(missing.get("originalReceipt").is_none());
    let (status, assignment) = server
        .post(
            server.assignment("prepare-recovery").to_string(),
            SUPERVISOR_TOKEN,
            "prepare-recovery",
        )
        .await;
    assert_eq!(status, 202, "{assignment}");
    let intent = server.skill("lost-skill");
    let (status, original) = server
        .post_operation(
            "skills:request",
            intent.to_string(),
            WORKER_TOKEN,
            "lost-skill",
        )
        .await;
    assert_eq!(status, 202, "{original}");
    let (status, recovered) = server
        .get(
            "results",
            "idempotencyKey=lost-skill&maxResponseBytes=8192",
            WORKER_TOKEN,
        )
        .await;
    assert_eq!(status, 200, "{recovered}");
    assert_eq!(recovered["found"], true);
    assert_eq!(recovered["originalReceipt"], original);
    assert_eq!(recovered["originalIntent"], intent);
    assert_eq!(
        recovered["summary"]["commandDelivery"],
        "COMMAND_DELIVERY_STATE_PENDING"
    );
    assert_eq!(
        recovered["summary"]["decision"]["executionId"],
        original["executionId"]
    );
    assert_eq!(recovered["history"].as_array().unwrap().len(), 1);
    assert_eq!(recovered["hasMore"], false);
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 1);
    let (status, foreign_key) = server
        .get("results", "idempotencyKey=lost-skill", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{foreign_key}");
    assert_eq!(foreign_key["found"], false);
    assert!(foreign_key.get("originalIntent").is_none());
    let (status, retry) = server
        .post_operation(
            "skills:request",
            intent.to_string(),
            WORKER_TOKEN,
            "lost-skill",
        )
        .await;
    assert_eq!(status, 202, "{retry}");
    assert_eq!(retry, original);
    let execution = original["executionId"]
        .as_str()
        .unwrap()
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    let (status, by_execution) = server
        .get(
            "results",
            &format!("executionId={execution}"),
            SUPERVISOR_TOKEN,
        )
        .await;
    assert_eq!(status, 200, "{by_execution}");
    assert_eq!(by_execution["summary"], recovered["summary"]);
    assert_eq!(by_execution["history"], recovered["history"]);
    assert!(by_execution.get("originalReceipt").is_none());
    assert!(by_execution.get("originalIntent").is_none());
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn context_refuses_json_expansion_even_when_complete_protobuf_fits_budget() {
    let mut fixture = fixture::Fixture::new();
    fixture.definition.tasks[0]
        .resources
        .extend((0..30).map(|index| format!("resource.{index:02}.{}", "a".repeat(70))));
    let server =
        Server::from_fixture(fixture, ClockMode::Fresh, Duration::from_mins(1), None).await;
    let (status, context) = server
        .get("context", "maxResponseBytes=8192", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{context}");
    assert_eq!(context["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(
        context["tasks"][0]["resources"].as_array().unwrap().len(),
        33
    );
    let json = serde_json::to_vec(&context).unwrap();
    assert!(json.len() > 4096 && json.len() <= 8192, "{}", json.len());
    let descriptor = prost_reflect::DescriptorPool::decode(
        include_bytes!("../../../proto/compatibility/draft-baselines/0030-swarm-context.binpb")
            .as_slice(),
    )
    .unwrap()
    .get_message_by_name("engram.demo.v1.MissionContext")
    .unwrap();
    let mut decoder = serde_json::Deserializer::from_slice(&json);
    let dynamic = prost_reflect::DynamicMessage::deserialize(descriptor, &mut decoder).unwrap();
    let typed = dynamic
        .transcode_to::<engram_core::demo::MissionContext>()
        .unwrap();
    assert!(typed.encoded_len() <= 4096, "{}", typed.encoded_len());
    println!(
        "actual context JSON={} bytes, equivalent protobuf={} bytes",
        json.len(),
        typed.encoded_len()
    );
    let (status, error) = server
        .get("context", "maxResponseBytes=4096", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_BUDGET_EXHAUSTED");
    assert_eq!(error["reason"], "RESPONSE_BUDGET_TOO_SMALL");
    assert!(error.get("tasks").is_none());
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn strict_queries_cannot_override_scope_or_hide_duplicate_selectors() {
    let server = Server::open().await;
    for query in [
        "missionId=AAAA",
        "max_tasks=1",
        "maxTasks=1&%6daxTasks=2",
        "maxTasks=01",
        "maxTasks=-1",
        "maxTasks=4294967296",
        "maxTasks=33",
        "expectedMissionSequence=1e0",
        "expectedMissionSequence=%2B1",
        "maxResponseBytes=4095",
        "maxResponseBytes=65537",
        "actorId=worker",
    ] {
        let (status, error) = server.get("context", query, SUPERVISOR_TOKEN).await;
        assert_eq!(status, 400, "{query}: {error}");
        assert_eq!(error["code"], "ERROR_CODE_INVALID_ARGUMENT");
    }
    let (status, stale) = server
        .get(
            "context",
            "expectedMissionSequence=18446744073709551615",
            SUPERVISOR_TOKEN,
        )
        .await;
    assert_eq!(status, 409, "{stale}");
    for query in [
        "",
        "idempotencyKey=own&executionId=AAAA",
        "idempotencyKey=own&idempotencyKey=another",
        "executionId=AAAAAA",
        "idempotencyKey=own&maxItems=65",
        "idempotencyKey=own&gatewaySession=forged",
        "idempotencyKey=own&afterMissionSequence=01",
        "idempotencyKey=own&missionId=AAAA",
    ] {
        let (status, error) = server.get("results", query, WORKER_TOKEN).await;
        assert_eq!(status, 400, "{query}: {error}");
        assert_eq!(error["code"], "ERROR_CODE_INVALID_ARGUMENT");
    }
    let (status, missing) = server
        .get(
            "results",
            "idempotencyKey=own&maxResponseBytes=0",
            WORKER_TOKEN,
        )
        .await;
    assert_eq!(status, 200, "{missing}");
    assert_eq!(missing["found"], false);
    assert_eq!(server.clock.calls.load(Ordering::Relaxed), 0);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn pending_gateway_is_bounded_and_no_receipt_is_created() {
    let server = Server::open_with(ClockMode::Pending, Duration::from_mins(1)).await;
    let (status, _) = server
        .post(
            server.assignment("prepare-timeout").to_string(),
            SUPERVISOR_TOKEN,
            "prepare-timeout",
        )
        .await;
    assert_eq!(status, 202);
    let started = Instant::now();
    let (status, error) = server
        .post_operation(
            "skills:request",
            server.skill("clock-timeout").to_string(),
            WORKER_TOKEN,
            "clock-timeout",
        )
        .await;
    assert_eq!(status, 503, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_DEPENDENCY_FAILED");
    assert!(started.elapsed() < Duration::from_secs(3));
    let (status, result) = server
        .get("results", "idempotencyKey=clock-timeout", WORKER_TOKEN)
        .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["found"], false);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn request_deadline_cuts_pending_body_and_releases_the_slot() {
    let server = Server::open().await;
    let (ready, response) = pending_body(&server);
    ready.await.unwrap();
    let response = response.await.unwrap();
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    assert!(response.contains("ERROR_CODE_DEPENDENCY_FAILED"));
    let (status, result) = server
        .get("results", "idempotencyKey=pending-body", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["found"], false);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn two_pending_bodies_refuse_a_third_session_request_then_revoke_cleanly() {
    let server = Server::open().await;
    let (ready_one, first) = pending_body(&server);
    ready_one.await.unwrap();
    let (ready_two, second) = pending_body(&server);
    ready_two.await.unwrap();
    let (status, error) = server.get("context", "", SUPERVISOR_TOKEN).await;
    assert_eq!(status, 429, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_RATE_LIMITED");
    server.revokers[0].revoke();
    for task in [first, second] {
        let response = task.await.unwrap();
        assert!(response.starts_with("HTTP/1.1 403"), "{response}");
    }
    let (status, worker) = server.get("context", "", WORKER_TOKEN).await;
    assert_eq!(status, 200, "{worker}");
    assert!(worker["tasks"].as_array().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn request_bounds_refuse_oversized_or_wrong_route_data_before_assignment() {
    let server = Server::open().await;
    let body = server.assignment("bounded-input").to_string();
    let valid = server.post_request(
        "assignments:request",
        &body,
        SUPERVISOR_TOKEN,
        "bounded-input",
    );
    let oversize = valid.split_once("\r\n\r\n").unwrap().0.replace(
        &format!("Content-Length: {}", body.len()),
        "Content-Length: 32769",
    );
    let requests = [
        format!("{oversize}\r\n\r\n"),
        valid.replace("Content-Type: application/json", "Content-Type: text/plain"),
        valid.replace(
            "Idempotency-Key: bounded-input",
            "Idempotency-Key: different-input",
        ),
        valid.replace(
            "assignments:request HTTP",
            "assignments:request?role=worker HTTP",
        ),
        valid.replace(
            "Connection: close",
            "Content-Encoding: gzip\r\nConnection: close",
        ),
        valid.replace(
            "Connection: close",
            &format!("X-Padding: {}\r\nConnection: close", "x".repeat(8192)),
        ),
    ];
    for (index, request) in requests.into_iter().enumerate() {
        let (status, error) = server.exchange(request).await;
        assert_eq!(
            status,
            if index == 5 { 403 } else { 400 },
            "{index}: {error}"
        );
    }
    let mut multiple = server.assignment("bounded-input");
    multiple["skill"] = server.skill("bounded-input")["skill"].clone();
    let (status, error) = server
        .post(multiple.to_string(), SUPERVISOR_TOKEN, "bounded-input")
        .await;
    assert_eq!(status, 400, "{error}");
    let (status, result) = server
        .get("results", "idempotencyKey=bounded-input", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["found"], false);
    let (status, receipt) = server.exchange(valid).await;
    assert_eq!(status, 202, "{receipt}");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn sequential_request_burst_has_a_bounded_window() {
    let server = Server::open().await;
    let started = Instant::now();
    for _ in 0..16 {
        let (status, error) = server
            .get("context", "unknown=field", SUPERVISOR_TOKEN)
            .await;
        assert_eq!(status, 400, "{error}");
    }
    let (status, error) = server
        .get("context", "unknown=field", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 429, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_RATE_LIMITED");
    println!(
        "17 sequential requests rate limited after {:?}",
        started.elapsed()
    );
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn owner_protobuf_budget_refusal_has_the_same_public_typed_error() {
    let mut fixture = fixture::Fixture::new();
    fixture.definition.tasks[0]
        .resources
        .extend((0..30).map(|index| format!("r.{index:02}.{}", "a".repeat(120))));
    let server =
        Server::from_fixture(fixture, ClockMode::Fresh, Duration::from_mins(1), None).await;
    let (status, whole) = server
        .get("context", "maxResponseBytes=8192", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{whole}");
    assert_eq!(whole["tasks"][0]["resources"].as_array().unwrap().len(), 33);
    let (status, error) = server
        .get("context", "maxResponseBytes=4096", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 400, "{error}");
    assert_eq!(error["code"], "ERROR_CODE_BUDGET_EXHAUSTED");
    assert_eq!(error["reason"], "RESPONSE_BUDGET_TOO_SMALL");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn persisted_denial_is_a_receipt_without_an_executable_command() {
    let server = Server::open_with(ClockMode::SafetyStopped, Duration::from_mins(1)).await;
    let (status, _) = server
        .post(
            server.assignment("prepare-denial").to_string(),
            SUPERVISOR_TOKEN,
            "prepare-denial",
        )
        .await;
    assert_eq!(status, 202);
    let (status, receipt) = server
        .post_operation(
            "skills:request",
            server.skill("denied-skill").to_string(),
            WORKER_TOKEN,
            "denied-skill",
        )
        .await;
    assert_eq!(status, 202, "{receipt}");
    assert_eq!(receipt["executionId"], "");
    assert!(!receipt["decisionId"].as_str().unwrap().is_empty());
    assert_eq!(
        receipt["error"]["reason"],
        "SIMULATION_DECISION_NOT_EXECUTABLE"
    );
    let (status, result) = server
        .get("results", "idempotencyKey=denied-skill", WORKER_TOKEN)
        .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["found"], true);
    assert_eq!(result["originalReceipt"], receipt);
    assert_eq!(result["summary"]["decision"]["executionId"], "");
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn dropped_response_body_recovers_the_original_execution_by_its_original_key() {
    let server = Server::open().await;
    let (status, _) = server
        .post(
            server.assignment("prepare-drop").to_string(),
            SUPERVISOR_TOKEN,
            "prepare-drop",
        )
        .await;
    assert_eq!(status, 202);
    let intent = server.skill("dropped-body");
    let request = server.post_request(
        "skills:request",
        &intent.to_string(),
        WORKER_TOKEN,
        "dropped-body",
    );
    let address = server.address;
    tokio::task::spawn_blocking(move || {
        let mut stream =
            std::net::TcpStream::connect_timeout(&address, Duration::from_secs(2)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            headers.push(byte[0]);
            assert!(headers.len() < 4096);
        }
        assert!(String::from_utf8(headers)
            .unwrap()
            .starts_with("HTTP/1.1 202"));
        // Drop this actual TCP stream without reading one receipt-body byte.
    })
    .await
    .unwrap();
    let (status, recovered) = server
        .get("results", "idempotencyKey=dropped-body", WORKER_TOKEN)
        .await;
    assert_eq!(status, 200, "{recovered}");
    assert_eq!(recovered["found"], true);
    assert_eq!(recovered["originalIntent"], intent);
    assert!(!recovered["originalReceipt"]["executionId"]
        .as_str()
        .unwrap()
        .is_empty());
    let (status, retry) = server
        .post_operation(
            "skills:request",
            intent.to_string(),
            WORKER_TOKEN,
            "dropped-body",
        )
        .await;
    assert_eq!(status, 202, "{retry}");
    assert_eq!(retry, recovered["originalReceipt"]);
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn context_json_budget_pages_whole_parents_without_skips_or_snapshot_changes() {
    let mut f = fixture::Fixture::new();
    for index in 0..20 {
        f.definition.tasks.push(engram_mission::TaskDefinition {
            task_name: format!("page-{index:02}"),
            resources: std::iter::once("zone.work-c1".into())
                .chain((0..5).map(|r| format!("resource.{index:02}.{r}.{}", "x".repeat(45))))
                .collect(),
        });
    }
    let expected = f
        .definition
        .tasks
        .iter()
        .map(|t| t.task_name.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let server = Server::from_fixture(f, ClockMode::Fresh, Duration::from_mins(1), None).await;
    let mut after = String::new();
    let mut sequence = String::from("0");
    let mut seen = std::collections::BTreeSet::new();
    let mut pages = 0;
    loop {
        let (status, context) = server.get("context", &format!("afterTaskName={after}&expectedMissionSequence={sequence}&maxTasks=32&maxResponseBytes=7168"), SUPERVISOR_TOKEN).await;
        assert_eq!(status, 200, "{context}");
        assert!(serde_json::to_vec(&context).unwrap().len() <= 7168);
        if sequence == "0" {
            sequence = context["missionSequence"].as_str().unwrap().into();
        }
        assert_eq!(context["missionSequence"], sequence);
        let tasks = context["tasks"].as_array().unwrap();
        assert!(!tasks.is_empty());
        for task in tasks {
            assert!(seen.insert(task["taskName"].as_str().unwrap().to_owned()));
        }
        pages += 1;
        assert!(pages <= 21);
        if !context["hasMore"].as_bool().unwrap() {
            break;
        }
        let next = context["nextTaskName"].as_str().unwrap();
        assert_eq!(next, tasks.last().unwrap()["taskName"]);
        assert!(next > after.as_str());
        after = next.into();
    }
    assert!(pages > 1);
    assert_eq!(seen, expected);
    let (status, worker) = server
        .get("context", "maxResponseBytes=7168", WORKER_TOKEN)
        .await;
    assert_eq!(status, 200);
    assert!(worker["tasks"].as_array().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL mission API harness"]
async fn context_json_budget_refuses_one_indivisible_parent() {
    let mut f = fixture::Fixture::new();
    f.definition.tasks[0]
        .resources
        .extend((0..58).map(|r| format!("resource.{r:02}.{}", "x".repeat(70))));
    let server = Server::from_fixture(f, ClockMode::Fresh, Duration::from_mins(1), None).await;
    let (status, error) = server
        .get(
            "context",
            "maxTasks=1&maxResponseBytes=7168",
            SUPERVISOR_TOKEN,
        )
        .await;
    assert_eq!(status, 400);
    assert_eq!(error["code"], "ERROR_CODE_BUDGET_EXHAUSTED");
}
