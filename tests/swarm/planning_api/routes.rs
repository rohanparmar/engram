//! Actual TCP and `PostgreSQL` fixtures; no operative policy or LIVE execution.

#[path = "../execution_owner/fixture.rs"]
#[allow(
    dead_code,
    reason = "shared original owner fixture also serves native execution tests"
)]
mod fixture;

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use engram_core::demo::{self, ProcessRole, Scope};
use engram_core::event::EventSchemaRegistration;
use engram_hub::mission::{execution_schema_registrations, mission_schema_registration};
use engram_inspector_api::swarm::mission::{
    router, GatewayClockFuture, GatewayClockSource, MissionApiConfig, MissionApiState,
    MissionSessionConfig, MissionSessionRevoker,
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

const SUPERVISOR_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const WORKER_TOKEN: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";

static REGISTRY: LazyLock<Vec<EventSchemaRegistration<'static>>> = LazyLock::new(|| {
    let mut registry = vec![
        mission_schema_registration(),
        engram_hub::mission::plan_schema_registration(),
    ];
    registry.extend(execution_schema_registrations());
    registry.push(engram_core::event::action_outcome_schema_registration());
    registry
});

// Planning never samples a gateway clock or grants an execution lease.
struct FixtureClock;
impl GatewayClockSource for FixtureClock {
    fn sample(&self) -> GatewayClockFuture<'_> {
        Box::pin(async { Err(MissionError::AdmissionDenied) })
    }
}

fn catalogue(f: &fixture::Fixture) -> demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
    let mut catalogue = demo::ConstructionPlanCatalogue {
        ancillary_task_names: Vec::new(),
        goal_sha256: f.definition.goal_sha256.to_vec(),
        design_sha256: f.definition.design_sha256.to_vec(),
        requirement_names: (0..96).map(|n| format!("requirement.{n}")).collect(),
        tasks: ["park-first", "park-second"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| demo::ConstructionPlanTaskDefinition {
                task_name: name.into(),
                requirement_names: (index * 48..(index + 1) * 48)
                    .map(|n| format!("requirement.{n}"))
                    .collect(),
                required_predecessors: vec![],
                stock_part_name: String::new(),
            })
            .collect(),
        ..Default::default()
    };
    catalogue.catalogue_sha256 = Sha256::digest(catalogue.encode_to_vec()).to_vec();
    catalogue
}

fn policy(f: &fixture::Fixture) -> engram_core::source_admission::SourceAdmissionPolicySnapshot {
    let mut policy: Value = serde_json::from_slice(f.policy().exact_bytes()).unwrap();
    for source in policy["sources"].as_array_mut().unwrap() {
        if source["source_actor_id"] == fixture::hex(f.source.as_bytes()) {
            source["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push("engram.swarm.plan.changed".into());
        }
    }
    engram_core::source_admission::SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&policy).unwrap().into_boxed_slice(),
    )
    .unwrap()
}

struct Server {
    address: SocketAddr,
    origin: String,
    fixture: fixture::Fixture,
    task: JoinHandle<()>,
    _revokers: Vec<MissionSessionRevoker>,
}

impl Server {
    async fn open() -> Self {
        let mut f = fixture::Fixture::new();
        f.definition.tasks.push(engram_mission::TaskDefinition {
            task_name: "park-second".into(),
            resources: vec![],
        });
        let admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
        f.setup(&admin).await;
        let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
        let profile = f.execution_profile(&url).await;
        let policy = policy(&f);
        let mut owner = f.open_with_policy(&url, &REGISTRY, policy).await;
        owner
            .create(&f.actor(ProcessRole::Operator), &f.definition, "create")
            .await
            .unwrap();
        let catalogue = catalogue(&f);
        owner
            .freeze_catalogue(
                &f.actor(ProcessRole::Operator),
                f.definition.scope.mission_id,
                &catalogue,
                "freeze",
            )
            .await
            .unwrap();
        let mut nominal = demo::ConstructionPlanNominalInputs {
            workers: vec![demo::ConstructionPlanWorkerBinding {
                worker_name: "C1".into(),
                robot_id: f.definition.robot_ids[0].as_bytes().to_vec(),
                manifest_sha256: profile.skills[0].manifest_sha256.clone(),
            }],
            task_qualifications: ["park-first", "park-second"]
                .into_iter()
                .map(|name| demo::ConstructionPlanTaskQualification {
                    task_name: name.into(),
                    allowed_combinations: vec![demo::ConstructionPlanWorkerCombination {
                        worker_names: vec!["C1".into()],
                    }],
                })
                .collect(),
            ..Default::default()
        };
        nominal.inputs_sha256 = Sha256::digest(nominal.encode_to_vec()).to_vec();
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
                run_id: s.run_id.as_bytes().to_vec(),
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
                expires_at: Instant::now() + Duration::from_mins(1),
            })
            .collect(),
        };
        let clock = Arc::new(FixtureClock);
        let (state, revokers) = MissionApiState::open_with_planning(
            config,
            Arc::new(Mutex::new(owner)),
            clock.clone(),
            nominal,
        )
        .unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, router(state)).await.unwrap();
        });
        Self {
            address,
            origin,
            fixture: f,
            task,
            _revokers: revokers,
        }
    }

    fn post_request(&self, operation: &str, body: &str, token: &str, key: &str) -> String {
        format!(
            "POST /v0/swarm/missions/{}/{operation} HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nAuthorization: Bearer {token}\r\nIdempotency-Key: {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            self.fixture.definition.scope.mission_id, self.address, self.origin, body.len(),
        )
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
#[ignore = "requires explicit owned PostgreSQL planning API harness"]
async fn preview_accept_and_read_are_scoped_and_keep_denominator() {
    let server = Server::open().await;
    let body = json!({"schemaVersion":"engram.swarm-demo/construction-plan-intent.v1", "missionId":base64::engine::general_purpose::STANDARD.encode(server.fixture.definition.scope.mission_id.as_bytes()), "idempotencyKey":"plan-one", "expectedRevision":"0", "nodes":[{"taskName":"park-first", "dependsOn":[], "preferredWorkerNames":["C1"]},{"taskName":"park-second","dependsOn":[],"preferredWorkerNames":["C1"]}]}).to_string();
    let (status, candidate) = server
        .post_operation("plans:propose", body.clone(), SUPERVISOR_TOKEN, "plan-one")
        .await;
    assert_eq!(status, 200, "{candidate}");
    let (status, context) = server
        .get("plans/context", "maxNodes=1", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{context}");
    assert_eq!(context["revision"], "0");
    assert_eq!(context["requiredCount"], 96);
    let hash = base64::engine::general_purpose::STANDARD
        .decode(candidate["intentSha256"].as_str().unwrap())
        .unwrap();
    let route = format!("plans/{}:accept", fixture::hex(&hash));
    let (status, receipt) = server
        .post_operation(&route, body.clone(), SUPERVISOR_TOKEN, "plan-one")
        .await;
    assert_eq!(status, 202, "{receipt}");
    assert_eq!(
        server
            .post_operation(&route, body.clone(), SUPERVISOR_TOKEN, "plan-one")
            .await,
        (202, receipt)
    );
    let (status, context) = server
        .get("plans/context", "maxNodes=1", SUPERVISOR_TOKEN)
        .await;
    assert_eq!(status, 200, "{context}");
    assert_eq!(context["revision"], "1");
    assert_eq!(context["requiredCount"], 96);
    assert_eq!(context["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(context["hasMore"], true);
    let (status, page) = server
        .get(
            "plans/context",
            "maxNodes=1&expectedRevision=1&afterTaskName=park-first",
            SUPERVISOR_TOKEN,
        )
        .await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(page["nodes"][0]["taskName"], "park-second");
    assert_eq!(page["requiredCount"], 96);
    assert_eq!(page["hasMore"], false);
    assert_eq!(
        server
            .post_operation("plans:propose", body.clone(), WORKER_TOKEN, "plan-one")
            .await
            .0,
        403
    );
    assert_eq!(server.get("plans/context", "", WORKER_TOKEN).await.0, 403);
    let mut forged: Value = serde_json::from_str(&body).unwrap();
    forged["nominalInputs"] = json!({});
    assert_eq!(
        server
            .post_operation(
                "plans:propose",
                forged.to_string(),
                SUPERVISOR_TOKEN,
                "plan-one"
            )
            .await
            .0,
        400
    );
    assert_eq!(
        server
            .post_operation(
                &format!("plans/{}:accept", "0".repeat(64)),
                body,
                SUPERVISOR_TOKEN,
                "plan-one"
            )
            .await
            .0,
        400
    );
}

#[tokio::test]
#[ignore = "requires explicit owned PostgreSQL planning API harness"]
async fn planning_routes_preserve_origin_scope_revision_and_field_guards() {
    let server = Server::open().await;
    for query in [
        "maxNodes=33",
        "maxNodes=1&maxNodes=2",
        "expectedRevision=1",
        "afterTaskName=park-first",
        "unknown=1",
    ] {
        let (status, _) = server.get("plans/context", query, SUPERVISOR_TOKEN).await;
        assert!(matches!(status, 400 | 409), "{query}: {status}");
    }
    let body=json!({"schemaVersion":"engram.swarm-demo/construction-plan-intent.v1","missionId":base64::engine::general_purpose::STANDARD.encode(server.fixture.definition.scope.mission_id.as_bytes()),"idempotencyKey":"guard","expectedRevision":"0","nodes":[]}).to_string();
    let request = server.post_request("plans:propose", &body, SUPERVISOR_TOKEN, "guard");
    assert_eq!(
        server
            .exchange(request.replace(
                &format!("Origin: {}", server.origin),
                "Origin: http://untrusted.invalid"
            ))
            .await
            .0,
        403
    );
    assert_eq!(
        server
            .exchange(server.post_request("plans:propose", &body, SUPERVISOR_TOKEN, "different"))
            .await
            .0,
        400
    );
    let wrong = server
        .post_request("plans:propose", &body, SUPERVISOR_TOKEN, "guard")
        .replace(
            &server.fixture.definition.scope.mission_id.to_string(),
            &uuid::Uuid::now_v7().to_string(),
        );
    assert_eq!(server.exchange(wrong).await.0, 403);
    let denied = server
        .post_request("plans:propose", &body, SUPERVISOR_TOKEN, "guard")
        .replace(
            "\r\nConnection: close",
            "\r\nCookie: presentation=anything\r\nConnection: close",
        );
    assert_eq!(server.exchange(denied).await.0, 403);
}
