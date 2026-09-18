//! Original deterministic route fixtures; never native physics or LIVE evidence.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use engram_core::demo::{
    MissionPhase, Pose, PresentationBody, PresentationEvent, PresentationSnapshot, RunMode, Scope,
    SimulationTime, SourceKind,
};
use engram_inspector_api::swarm::{
    router, AssetLimits, PresentationConfig, PresentationError, PresentationPublisher,
    PresentationState, SessionRevoker,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const WORKER_TOKEN: &str = "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789";
const MISSION: &str = "01954ec3-1000-7000-8000-000000000003";
const ORIGIN: &str = "http://127.0.0.1:5190";
type Mutation<T> = (&'static str, fn(&mut T));

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct SceneFixture {
    root: PathBuf,
    manifest: Vec<u8>,
    sha256: [u8; 32],
}

impl SceneFixture {
    fn new() -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "engram-presentation-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir(&root).unwrap();
        let files = [
            (
                "scene.xml",
                "PHYSICS_RECIPE",
                b"<mujoco><worldbody/></mujoco>".as_slice(),
            ),
            (
                "RIGHTS.txt",
                "RIGHTS_DOCUMENT",
                b"Original test fixture. Apache-2.0.\n".as_slice(),
            ),
        ];
        let assets: Vec<Value> = files
            .iter()
            .map(|(path, kind, bytes)| {
                std::fs::write(root.join(path), bytes).unwrap();
                json!({
                    "path": path, "kind": kind, "size_bytes": bytes.len(),
                    "sha256": format!("{:x}", Sha256::digest(bytes)),
                    "provenance": "AUTHORED", "license_note": "Original test fixture",
                    "rights": {"status": "PERMITTED", "holder": "Engram contributors",
                        "license_id": "Apache-2.0", "redistribution_allowed": true,
                        "evidence_path": "RIGHTS.txt"}
                })
            })
            .collect();
        let manifest = serde_json::to_vec(&json!({
            "schema_version": "engram.swarm-demo/scene.v1",
            "asset_schema_version": "engram.swarm-demo/asset.v1",
            "scene_id": "original-route-test", "source_kind": "AUTHORED", "units": "m", "up_axis": "Z",
            "assets": assets, "physics_recipe_path": "scene.xml",
            "view_from_scene": {"position_m": [0,0,0], "quaternion_xyzw": [-std::f64::consts::FRAC_1_SQRT_2,0,0,std::f64::consts::FRAC_1_SQRT_2]},
            "work_zones": [{"id": "work", "center": {"position_m": [0,0,0], "quaternion_xyzw": [0,0,0,1]}, "half_extents_m": [1,1,1]}], "evidence_class": "PREPARED_SIMULATION_ASSET"
        })).unwrap();
        std::fs::write(root.join("scene-package.json"), &manifest).unwrap();
        Self {
            root,
            sha256: Sha256::digest(&manifest).into(),
            manifest,
        }
    }

    fn open(
        &self,
        lifetime: Duration,
    ) -> (PresentationState, PresentationPublisher, SessionRevoker) {
        let mut config = self.configuration();
        config.session_expires_at = Instant::now() + lifetime;
        PresentationState::open(
            config,
            &self.root,
            AssetLimits {
                max_asset_bytes: 1024,
                max_total_bytes: 2048,
            },
        )
        .unwrap()
    }

    fn configuration(&self) -> PresentationConfig {
        PresentationConfig {
            origin: ORIGIN.into(),
            scope: scope(),
            scene_sha256: self.sha256,
            configuration_sha256: [0xcd; 32],
            body_names: BTreeSet::from(["C1.base".into()]),
            robots: std::collections::BTreeMap::new(),
            session_token: TOKEN.into(),
            session_expires_at: Instant::now() + Duration::from_mins(1),
        }
    }

    fn change_manifest(&mut self, mutation: impl FnOnce(&mut Value)) {
        let mut manifest: Value = serde_json::from_slice(&self.manifest).unwrap();
        mutation(&mut manifest);
        self.manifest = serde_json::to_vec(&manifest).unwrap();
        self.sha256 = Sha256::digest(&self.manifest).into();
        std::fs::write(self.root.join("scene-package.json"), &self.manifest).unwrap();
    }

    fn snapshot(&self, tick: u64, cursor: u64) -> PresentationSnapshot {
        PresentationSnapshot {
            schema_version: "engram.swarm-demo/presentation.v1".into(),
            scope: Some(scope()),
            time: Some(SimulationTime {
                run_id: scope().run_id,
                epoch: 1,
                tick,
                dt_numerator: 1,
                dt_denominator: 500,
            }),
            mode: RunMode::Deterministic.into(),
            scene_sha256: self.sha256.to_vec(),
            cursor,
            bodies: vec![PresentationBody {
                body_name: "C1.base".into(),
                pose: Some(Pose {
                    x_m: 1.25,
                    y_m: -2.5,
                    z_m: 0.3,
                    qw: 1.0,
                    ..Pose::default()
                }),
            }],
            mission_phase: MissionPhase::Paused.into(),
            simulated_body_count: 7,
            active_robot_count: 6,
            parked_robot_count: 1,
            logical_agent_count: 0,
            active_model_calls: 0,
            source_kind: SourceKind::Authored.into(),
            energy_multiplier: 1.0,
            wear_multiplier: 1.0,
            events: vec![],
            configuration_sha256: vec![0xcd; 32],
            presentation_sequence: 0,
            workers: vec![],
        }
    }
}

impl Drop for SceneFixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn scope() -> Scope {
    let id = |value: &str| uuid::Uuid::parse_str(value).unwrap().as_bytes().to_vec();
    Scope {
        tenant_id: id("01954ec3-1000-7000-8000-000000000001"),
        site_id: id("01954ec3-1000-7000-8000-000000000002"),
        mission_id: id(MISSION),
        run_id: id("01954ec3-1000-7000-8000-000000000004"),
        purpose: "SIMULATED_ROUTE_TEST".into(),
    }
}

fn request(path: &str, token: Option<&str>) -> Request<Body> {
    let mut request = Request::builder()
        .uri(path)
        .header("host", "127.0.0.1:5190")
        .header("origin", ORIGIN)
        .header("sec-fetch-site", "same-origin");
    if let Some(token) = token {
        request = request.header("cookie", format!("engram_swarm_presentation={token}"));
    }
    request.body(Body::empty()).unwrap()
}

async fn first_snapshot(body: &mut Body) -> Value {
    let frame = tokio::time::timeout(Duration::from_secs(2), body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data()
        .unwrap();
    let text = std::str::from_utf8(&frame).unwrap();
    assert!(text.contains("event: snapshot\n"), "{text}");
    serde_json::from_str(
        text.lines()
            .find_map(|line| line.strip_prefix("data: "))
            .unwrap(),
    )
    .unwrap()
}

const INVALID_SNAPSHOTS: &[Mutation<PresentationSnapshot>] = &[
    ("unknown body", |s| {
        s.bodies[0].body_name = "other.base".into();
    }),
    ("missing body", |s| s.bodies.clear()),
    ("duplicate body", |s| s.bodies.push(s.bodies[0].clone())),
    ("non-finite pose", |s| {
        s.bodies[0].pose.as_mut().unwrap().x_m = f64::NAN;
    }),
    ("non-unit rotation", |s| {
        s.bodies[0].pose.as_mut().unwrap().qw = 2.0;
    }),
    ("unbounded position", |s| {
        s.bodies[0].pose.as_mut().unwrap().y_m = 100_001.0;
    }),
    ("missing pose", |s| s.bodies[0].pose = None),
    ("wrong run", |s| {
        s.time.as_mut().unwrap().run_id = scope().site_id;
    }),
    ("zero time ratio", |s| {
        s.time.as_mut().unwrap().dt_denominator = 0;
    }),
    ("unspecified mode", |s| s.mode = 0),
    ("unspecified phase", |s| s.mission_phase = 0),
    ("unspecified provenance", |s| s.source_kind = 0),
    ("zero energy multiplier", |s| s.energy_multiplier = 0.0),
    ("non-finite wear multiplier", |s| {
        s.wear_multiplier = f64::INFINITY;
    }),
    ("wrong scope", |s| {
        s.scope.as_mut().unwrap().purpose = "other".into();
    }),
    ("wrong scene", |s| s.scene_sha256 = vec![0; 32]),
    ("wrong configuration", |s| {
        s.configuration_sha256 = vec![0; 32];
    }),
    ("missing configuration", |s| s.configuration_sha256.clear()),
    ("caller-owned sequence", |s| s.presentation_sequence = 99),
    ("unknown schema", |s| s.schema_version = "future".into()),
    ("future event", |s| {
        s.events = vec![PresentationEvent {
            cursor: 8,
            kind: "NOTE".into(),
            summary: "Original test".into(),
            subject_name: String::new(),
        }];
    }),
    ("oversized summary", |s| {
        s.events = vec![PresentationEvent {
            cursor: 7,
            kind: "NOTE".into(),
            summary: "x".repeat(2049),
            subject_name: String::new(),
        }];
    }),
    ("oversized event list", |s| {
        s.events = vec![
            PresentationEvent {
                cursor: 7,
                kind: "NOTE".into(),
                summary: "Original test".into(),
                subject_name: String::new()
            };
            129
        ];
    }),
];

const INVALID_MANIFESTS: &[Mutation<Value>] = &[
    ("traversal", |m| {
        m["assets"][0]["path"] = json!("../scene.xml");
    }),
    ("absolute", |m| m["assets"][0]["path"] = json!("/scene.xml")),
    ("backslash", |m| {
        m["assets"][0]["path"] = json!("folder\\scene.xml");
    }),
    ("mismatched size", |m| {
        m["assets"][0]["size_bytes"] = json!(1);
    }),
    ("oversized file", |m| {
        m["assets"][0]["size_bytes"] = json!(1025);
    }),
    ("unknown rights", |m| {
        m["assets"][0]["rights"]["status"] = json!("UNKNOWN");
    }),
    ("no redistribution", |m| {
        m["assets"][0]["rights"]["redistribution_allowed"] = json!(false);
    }),
    ("unlisted proof", |m| {
        m["assets"][0]["rights"]["evidence_path"] = json!("missing.txt");
    }),
    ("wrong MIME kind", |m| {
        m["assets"][0]["kind"] = json!("MESH_GLB");
    }),
    ("unknown root field", |m| {
        m["download_url"] = json!("https://invalid.invalid/never-fetch");
    }),
    ("case alias", |m| {
        let mut duplicate = m["assets"][0].clone();
        duplicate["path"] = json!("SCENE.xml");
        m["assets"].as_array_mut().unwrap().push(duplicate);
    }),
];

#[tokio::test]
async fn presentation_session_alone_reads_complete_canonical_snapshot() {
    let fixture = SceneFixture::new();
    let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
    publisher
        .publish(fixture.snapshot(250, 9_007_199_254_740_993))
        .unwrap();
    let app = router(state);
    let path = format!("/v0/swarm/missions/{MISSION}/stream");
    for token in [None, Some(WORKER_TOKEN)] {
        let response = app.clone().oneshot(request(&path, token)).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!response
            .headers()
            .contains_key("access-control-allow-origin"));
    }
    let response = app.oneshot(request(&path, Some(TOKEN))).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let frame = first_snapshot(&mut response.into_body()).await;
    assert_eq!(frame["cursor"], "9007199254740993");
    assert_eq!(frame["time"]["tick"], "250");
    assert_eq!(frame["mode"], "RUN_MODE_DETERMINISTIC");
    assert_eq!(frame["bodies"][0]["pose"]["xM"], 1.25);
    assert_eq!(frame["simulatedBodyCount"], 7);
    assert_eq!(frame["activeModelCalls"], 0);
    assert_eq!(
        frame["configurationSha256"],
        "zc3Nzc3Nzc3Nzc3Nzc3Nzc3Nzc3Nzc3Nzc3Nzc3Nzc0="
    );
    assert_eq!(frame["presentationSequence"], "1");
}

#[tokio::test]
async fn revoked_and_expired_sessions_cut_existing_streams_and_new_reads() {
    for expire in [false, true] {
        let fixture = SceneFixture::new();
        let lifetime = if expire {
            Duration::from_millis(150)
        } else {
            Duration::from_mins(1)
        };
        let (state, publisher, revoker) = fixture.open(lifetime);
        publisher.publish(fixture.snapshot(250, 1)).unwrap();
        let app = router(state);
        let path = format!("/v0/swarm/missions/{MISSION}/stream");
        let mut body = app
            .clone()
            .oneshot(request(&path, Some(TOKEN)))
            .await
            .unwrap()
            .into_body();
        assert_eq!(first_snapshot(&mut body).await["time"]["tick"], "250");
        if !expire {
            revoker.revoke();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(800), body.frame())
                .await
                .expect("session termination wakes the existing stream")
                .is_none()
        );
        publisher.publish(fixture.snapshot(251, 1)).unwrap();
        let response = app.oneshot(request(&path, Some(TOKEN))).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn complete_latest_snapshot_survives_slow_consumers_reconnect_and_epoch_changes() {
    let fixture = SceneFixture::new();
    let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
    publisher.publish(fixture.snapshot(250, 7)).unwrap();
    let app = router(state);
    let path = format!("/v0/swarm/missions/{MISSION}/stream");
    let mut body = app
        .clone()
        .oneshot(request(&path, Some(TOKEN)))
        .await
        .unwrap()
        .into_body();
    assert_eq!(first_snapshot(&mut body).await["time"]["tick"], "250");
    for tick in 251..=1000 {
        publisher.publish(fixture.snapshot(tick, 7)).unwrap();
    }
    let latest = first_snapshot(&mut body).await;
    assert_eq!(latest["time"]["tick"], "1000");
    assert_eq!(latest["cursor"], "7");
    assert_eq!(latest["bodies"].as_array().unwrap().len(), 1);
    assert_eq!(
        publisher.publish(fixture.snapshot(999, 7)),
        Err(PresentationError::StaleRevision)
    );
    assert_eq!(
        publisher.publish(fixture.snapshot(1001, 6)),
        Err(PresentationError::StaleRevision)
    );
    let mut epoch = fixture.snapshot(0, 8);
    epoch.time.as_mut().unwrap().epoch = 2;
    publisher.publish(epoch.clone()).unwrap();
    assert_eq!(first_snapshot(&mut body).await["time"]["epoch"], "2");
    assert_eq!(
        publisher.publish(fixture.snapshot(1001, 9)),
        Err(PresentationError::StaleRevision)
    );
    let mut conflict = epoch.clone();
    conflict.mission_phase = MissionPhase::Complete.into();
    assert_eq!(
        publisher.publish(conflict),
        Err(PresentationError::StaleRevision)
    );
    publisher.publish(epoch).unwrap();
    let mut reconnect = request(&path, Some(TOKEN));
    reconnect
        .headers_mut()
        .insert("last-event-id", "18446744073709551615".parse().unwrap());
    let response = app.oneshot(reconnect).await.unwrap();
    let resumed = first_snapshot(&mut response.into_body()).await;
    assert_eq!(resumed["cursor"], "8");
    assert_eq!(resumed["time"]["epoch"], "2");
    assert_eq!(resumed["missionPhase"], "MISSION_PHASE_PAUSED");
}

#[tokio::test]
async fn paused_call_counts_advance_presentation_sequence_without_inventing_physics_or_events() {
    let fixture = SceneFixture::new();
    let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
    publisher.publish(fixture.snapshot(250, 7)).unwrap();
    let app = router(state);
    let path = format!("/v0/swarm/missions/{MISSION}/stream");
    let mut body = app
        .oneshot(request(&path, Some(TOKEN)))
        .await
        .unwrap()
        .into_body();
    let initial = first_snapshot(&mut body).await;
    let mut active = fixture.snapshot(250, 7);
    active.active_model_calls = 2;
    active.logical_agent_count = 3;
    publisher
        .publish(active)
        .expect("truthful paused call counts are publishable");
    let updated = first_snapshot(&mut body).await;
    assert_eq!(initial["presentationSequence"], "1");
    assert_eq!(updated["presentationSequence"], "2");
    assert_eq!(updated["activeModelCalls"], 2);
    assert_eq!(updated["logicalAgentCount"], 3);
    assert_eq!(updated["time"], initial["time"]);
    assert_eq!(updated["cursor"], initial["cursor"]);
    assert_eq!(updated["bodies"], initial["bodies"]);
    assert_eq!(updated["missionPhase"], initial["missionPhase"]);
    assert_eq!(updated["events"], initial["events"]);
    let mut invented_pose = fixture.snapshot(250, 8);
    invented_pose.bodies[0].pose.as_mut().unwrap().x_m = 2.0;
    assert_eq!(
        publisher.publish(invented_pose),
        Err(PresentationError::StaleRevision)
    );
    let mut invented_phase = fixture.snapshot(251, 7);
    invented_phase.mission_phase = MissionPhase::Complete.into();
    assert_eq!(
        publisher.publish(invented_phase),
        Err(PresentationError::StaleRevision)
    );
    for change in [
        |s: &mut PresentationSnapshot| s.mode = RunMode::Live.into(),
        |s: &mut PresentationSnapshot| s.time.as_mut().unwrap().dt_denominator = 240,
        |s: &mut PresentationSnapshot| s.energy_multiplier = 2.0,
        |s: &mut PresentationSnapshot| s.wear_multiplier = 2.0,
    ] {
        let mut changed = fixture.snapshot(251, 8);
        change(&mut changed);
        assert_eq!(
            publisher.publish(changed),
            Err(PresentationError::InvalidArgument)
        );
    }
    let mut advanced = fixture.snapshot(251, 8);
    advanced.mission_phase = MissionPhase::Complete.into();
    advanced.bodies[0].pose.as_mut().unwrap().x_m = 2.0;
    publisher.publish(advanced).unwrap();
    let accepted = first_snapshot(&mut body).await;
    assert_eq!(accepted["presentationSequence"], "3");
    assert_eq!(accepted["time"]["tick"], "251");
    assert_eq!(accepted["cursor"], "8");
}

#[tokio::test]
async fn malformed_or_unregistered_native_snapshots_never_replace_the_visible_frame() {
    let fixture = SceneFixture::new();
    let path = format!("/v0/swarm/missions/{MISSION}/stream");
    for (case, mutate) in INVALID_SNAPSHOTS {
        let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
        let mut invalid = fixture.snapshot(251, 7);
        mutate(&mut invalid);
        assert_eq!(
            publisher.publish(invalid),
            Err(PresentationError::InvalidArgument),
            "{case}"
        );
        let app = router(state);
        assert_eq!(
            app.clone()
                .oneshot(request(&path, Some(TOKEN)))
                .await
                .unwrap()
                .status(),
            StatusCode::SERVICE_UNAVAILABLE,
            "{case}"
        );
        publisher.publish(fixture.snapshot(250, 7)).unwrap();
        let mut invalid = fixture.snapshot(251, 7);
        mutate(&mut invalid);
        assert_eq!(
            publisher.publish(invalid),
            Err(PresentationError::InvalidArgument),
            "{case}"
        );
        let response = app.oneshot(request(&path, Some(TOKEN))).await.unwrap();
        assert_eq!(
            first_snapshot(&mut response.into_body()).await["time"]["tick"],
            "250",
            "{case}"
        );
    }
}

#[tokio::test]
async fn session_reads_only_exact_immutable_manifest_and_listed_asset_bytes() {
    let fixture = SceneFixture::new();
    std::fs::write(fixture.root.join("private.txt"), "not in the manifest").unwrap();
    let (state, _publisher, _revoker) = fixture.open(Duration::from_mins(1));
    let app = router(state);
    let prefix = format!("/v0/swarm/assets/{:x}", Sha256::digest(&fixture.manifest));
    let response = app
        .clone()
        .oneshot(request(
            &format!("{prefix}/scene-package.json"),
            Some(TOKEN),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "application/json");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .as_ref(),
        fixture.manifest
    );
    std::fs::write(
        fixture.root.join("RIGHTS.txt"),
        "changed after installation",
    )
    .unwrap();
    let response = app
        .clone()
        .oneshot(request(&format!("{prefix}/RIGHTS.txt"), Some(TOKEN)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"],
        "text/plain; charset=utf-8"
    );
    assert_eq!(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .as_ref(),
        b"Original test fixture. Apache-2.0.\n"
    );
    for path in [
        format!("{prefix}/private.txt"),
        format!("{prefix}/../private.txt"),
        format!("{prefix}/%2e%2e/private.txt"),
        format!("{prefix}/RIGHTS.txt?download=1"),
        format!("/v0/swarm/assets/{}/RIGHTS.txt", "0".repeat(64)),
    ] {
        let response = app
            .clone()
            .oneshot(request(&path, Some(TOKEN)))
            .await
            .unwrap();
        assert!(!response.status().is_success(), "{path}");
    }
    let response = app
        .oneshot(request(&format!("{prefix}/RIGHTS.txt"), Some(WORKER_TOKEN)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn read_routes_reject_origin_host_credential_confusion_and_non_get_methods() {
    let fixture = SceneFixture::new();
    let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
    publisher.publish(fixture.snapshot(250, 1)).unwrap();
    let app = router(state);
    let paths = [
        format!("/v0/swarm/missions/{MISSION}/stream"),
        format!(
            "/v0/swarm/assets/{:x}/scene-package.json",
            Sha256::digest(&fixture.manifest)
        ),
    ];
    for path in paths {
        for (header, value) in [
            ("origin", "http://evil.invalid"),
            ("origin", "null"),
            ("host", "localhost:5190"),
            ("host", "127.0.0.1:5191"),
            ("sec-fetch-site", "cross-site"),
            ("authorization", "Bearer worker-only"),
            ("x-engram-role", "Presentation"),
        ] {
            let mut attempt = request(&path, Some(TOKEN));
            attempt.headers_mut().insert(header, value.parse().unwrap());
            let response = app.clone().oneshot(attempt).await.unwrap();
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{path} {header} {value}"
            );
            assert!(!response
                .headers()
                .contains_key("access-control-allow-origin"));
            let error: Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            assert_eq!(error["code"], "ERROR_CODE_SCOPE_DENIED");
            assert_eq!(error["reason"], "ERROR_CODE_SCOPE_DENIED");
            assert_eq!(error["retryable"], false);
            assert_eq!(error.as_object().unwrap().len(), 4);
        }
        for header in ["host", "origin", "cookie"] {
            let mut attempt = request(&path, Some(TOKEN));
            let duplicate = attempt.headers()[header].clone();
            attempt.headers_mut().append(header, duplicate);
            assert_eq!(
                app.clone().oneshot(attempt).await.unwrap().status(),
                StatusCode::FORBIDDEN,
                "duplicate {header}"
            );
        }
        for method in ["HEAD", "POST", "OPTIONS", "DELETE"] {
            let mut attempt = request(&path, Some(TOKEN));
            *attempt.method_mut() = method.parse().unwrap();
            assert_eq!(
                app.clone().oneshot(attempt).await.unwrap().status(),
                StatusCode::BAD_REQUEST,
                "{method}"
            );
        }
    }
}

#[tokio::test]
async fn at_most_eight_presentation_streams_hold_buffers_and_dropping_one_releases_capacity() {
    let fixture = SceneFixture::new();
    let (state, publisher, _revoker) = fixture.open(Duration::from_mins(1));
    publisher.publish(fixture.snapshot(250, 1)).unwrap();
    let app = router(state);
    let path = format!("/v0/swarm/missions/{MISSION}/stream");
    let mut bodies = Vec::new();
    for _ in 0..8 {
        let response = app
            .clone()
            .oneshot(request(&path, Some(TOKEN)))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        bodies.push(response.into_body());
    }
    assert_eq!(
        app.clone()
            .oneshot(request(&path, Some(TOKEN)))
            .await
            .unwrap()
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
    drop(bodies.pop());
    assert_eq!(
        app.oneshot(request(&path, Some(TOKEN)))
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
}

#[test]
fn asset_installation_refuses_symlinks_wrong_bytes_unsafe_indexes_and_resource_overflows() {
    let rejects = |fixture: &SceneFixture, root: &std::path::Path| {
        assert!(PresentationState::open(
            fixture.configuration(),
            root,
            AssetLimits {
                max_asset_bytes: 1024,
                max_total_bytes: 2048
            }
        )
        .is_err());
    };
    let fixture = SceneFixture::new();
    std::fs::write(fixture.root.join("scene-package.json"), b"{}").unwrap();
    rejects(&fixture, &fixture.root);
    let fixture = SceneFixture::new();
    std::fs::write(
        fixture.root.join("RIGHTS.txt"),
        b"Original Xest fixture. Apache-2.0.\n",
    )
    .unwrap();
    rejects(&fixture, &fixture.root);
    let fixture = SceneFixture::new();
    std::fs::remove_file(fixture.root.join("scene.xml")).unwrap();
    std::fs::create_dir(fixture.root.join("scene.xml")).unwrap();
    rejects(&fixture, &fixture.root);
    let fixture = SceneFixture::new();
    let outside = SceneFixture::new();
    std::fs::remove_file(fixture.root.join("scene.xml")).unwrap();
    std::os::unix::fs::symlink(
        outside.root.join("scene.xml"),
        fixture.root.join("scene.xml"),
    )
    .unwrap();
    rejects(&fixture, &fixture.root);
    std::os::unix::fs::symlink(&outside.root, fixture.root.join("alias")).unwrap();
    rejects(&outside, &fixture.root.join("alias"));
    for (case, mutate) in INVALID_MANIFESTS {
        let mut fixture = SceneFixture::new();
        fixture.change_manifest(mutate);
        assert!(
            PresentationState::open(
                fixture.configuration(),
                &fixture.root,
                AssetLimits {
                    max_asset_bytes: 1024,
                    max_total_bytes: 2048
                }
            )
            .is_err(),
            "{case}"
        );
    }
    let fixture = SceneFixture::new();
    for limits in [
        AssetLimits {
            max_asset_bytes: 0,
            max_total_bytes: 2048,
        },
        AssetLimits {
            max_asset_bytes: 128 * 1024 * 1024 + 1,
            max_total_bytes: 256 * 1024 * 1024,
        },
        AssetLimits {
            max_asset_bytes: 1024,
            max_total_bytes: 256 * 1024 * 1024 + 1,
        },
        AssetLimits {
            max_asset_bytes: 34,
            max_total_bytes: 34,
        },
    ] {
        assert!(PresentationState::open(fixture.configuration(), &fixture.root, limits).is_err());
    }
}

#[tokio::test]
async fn original_authored_bundle_serves_its_exact_declared_rad_bytes() {
    let fixture = SceneFixture::new();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .join("demo/swarm/assets/authored-worksite-v1");
    let manifest = std::fs::read(root.join("scene-package.json")).unwrap();
    // Exact source-bundle bytes, distinct from the importer's canonical cache
    // manifest (9ea05a...). This test qualifies only immutable route loading.
    assert_eq!(
        format!("{:x}", Sha256::digest(&manifest)),
        "e42db6a1c2b8364777116a8a5678423f992e5f8233587cdaed141195dcb9fdeb"
    );
    let mut config = fixture.configuration();
    config.scene_sha256 = Sha256::digest(&manifest).into();
    let (state, _publisher, _revoker) = PresentationState::open(
        config,
        &root,
        AssetLimits {
            max_asset_bytes: 8 * 1024 * 1024,
            max_total_bytes: 16 * 1024 * 1024,
        },
    )
    .unwrap();
    let response = router(state).oneshot(request(
        "/v0/swarm/assets/e42db6a1c2b8364777116a8a5678423f992e5f8233587cdaed141195dcb9fdeb/world.rad",
        Some(TOKEN))).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"],
        "application/octet-stream"
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(bytes.len(), 5_132_272);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        "fce49ffe1c19a842c8a40ff03babd1324a326c2b7297fade89e8512d79540740"
    );
}

#[tokio::test]
async fn actual_loopback_http_delivers_snapshot_assets_and_revocation_without_mutation_routes() {
    let fixture = SceneFixture::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let mut config = fixture.configuration();
    config.origin = format!("http://{address}");
    let (state, publisher, revoker) = PresentationState::open(
        config,
        &fixture.root,
        AssetLimits {
            max_asset_bytes: 1024,
            max_total_bytes: 2048,
        },
    )
    .unwrap();
    publisher.publish(fixture.snapshot(250, 1)).unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, router(state)).await.unwrap();
    });
    let client = hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
        .build_http::<Body>();
    let local_request = |path: &str| {
        let mut request = request(&format!("http://{address}{path}"), Some(TOKEN));
        request
            .headers_mut()
            .insert("host", address.to_string().parse().unwrap());
        request
            .headers_mut()
            .insert("origin", format!("http://{address}").parse().unwrap());
        request
    };
    let response = client
        .request(local_request(&format!(
            "/v0/swarm/missions/{MISSION}/stream"
        )))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut body = Body::new(response.into_body());
    assert_eq!(first_snapshot(&mut body).await["time"]["tick"], "250");
    publisher.publish(fixture.snapshot(251, 1)).unwrap();
    assert_eq!(first_snapshot(&mut body).await["time"]["tick"], "251");
    let response = client
        .request(local_request(&format!(
            "/v0/swarm/assets/{:x}/RIGHTS.txt",
            Sha256::digest(&fixture.manifest)
        )))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .as_ref(),
        b"Original test fixture. Apache-2.0.\n"
    );
    revoker.revoke();
    assert!(tokio::time::timeout(Duration::from_secs(1), body.frame())
        .await
        .unwrap()
        .is_none());
    let response = client
        .request(local_request(&format!(
            "/v0/swarm/missions/{MISSION}/stream"
        )))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    drop(client);
    server.abort();
    assert!(server.await.unwrap_err().is_cancelled());
}
