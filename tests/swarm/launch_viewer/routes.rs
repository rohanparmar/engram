//! Synthetic route fixtures; built-UI qualification is a separate ignored case.

mod built;
mod files;

use std::collections::BTreeSet;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use engram_core::demo::{
    MissionPhase, Pose, PresentationBody, PresentationSnapshot, RunMode, Scope, SimulationTime,
    SourceKind,
};
use engram_inspector_api::swarm::{launch_viewer, PresentationConfig};
use http_body_util::BodyExt as _;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use tower::ServiceExt as _;
use uuid::Uuid;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const MISSION: &str = "01954ec3-1000-7000-8000-000000000003";
const ORIGIN: &str = "http://127.0.0.1:5190";
const HTML: &[u8] = b"<!doctype html><html><head><script type=\"module\" src=\"/assets/index-test.js\"></script></head><body>Original route fixture</body></html>";

struct Fixture {
    root: PathBuf,
    scene_sha256: [u8; 32],
}

impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("engram-launch-viewer-{}", Uuid::now_v7()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .unwrap();
        let mut fixture = Self {
            root,
            scene_sha256: [0; 32],
        };
        for path in ["scene", "ui", "ui/assets"] {
            std::fs::create_dir(fixture.root.join(path)).unwrap();
        }
        let mut assets = Vec::new();
        for (path, kind, bytes) in [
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
        ] {
            std::fs::write(fixture.root.join("scene").join(path), bytes).unwrap();
            assets.push(json!({
                "path":path,"kind":kind,"size_bytes":bytes.len(),
                "sha256":format!("{:x}", Sha256::digest(bytes)),
                "provenance":"AUTHORED","license_note":"Original test fixture",
                "rights":{"status":"PERMITTED","holder":"Engram contributors",
                    "license_id":"Apache-2.0","redistribution_allowed":true,"evidence_path":"RIGHTS.txt"}
            }));
        }
        let manifest = serde_json::to_vec(&json!({
            "schema_version":"engram.swarm-demo/scene.v1","asset_schema_version":"engram.swarm-demo/asset.v1",
            "scene_id":"original-launch-route-test","source_kind":"AUTHORED","units":"m","up_axis":"Z",
            "assets":assets,"physics_recipe_path":"scene.xml",
            "view_from_scene":{"position_m":[0,0,0],"quaternion_xyzw":[-std::f64::consts::FRAC_1_SQRT_2,0,0,std::f64::consts::FRAC_1_SQRT_2]},
            "work_zones":[{"id":"work","center":{"position_m":[0,0,0],"quaternion_xyzw":[0,0,0,1]},"half_extents_m":[1,1,1]}],
            "evidence_class":"PREPARED_SIMULATION_ASSET"
        })).unwrap();
        fixture.scene_sha256 = Sha256::digest(&manifest).into();
        std::fs::write(fixture.root.join("scene/scene-package.json"), manifest).unwrap();
        std::fs::write(fixture.root.join("ui/index.html"), HTML).unwrap();
        std::fs::write(
            fixture.root.join("ui/assets/index-test.js"),
            b"export const fixture = true;\n",
        )
        .unwrap();
        fixture
    }

    fn config(&self) -> PresentationConfig {
        let id = |s: &str| Uuid::parse_str(s).unwrap().as_bytes().to_vec();
        PresentationConfig {
            origin: ORIGIN.into(),
            scope: Scope {
                tenant_id: id("01954ec3-1000-7000-8000-000000000001"),
                site_id: id("01954ec3-1000-7000-8000-000000000002"),
                mission_id: id(MISSION),
                run_id: id("01954ec3-1000-7000-8000-000000000004"),
                purpose: "SYNTHETIC_VIEWER_ROUTE".into(),
            },
            scene_sha256: self.scene_sha256,
            configuration_sha256: [0xcd; 32],
            body_names: BTreeSet::from(["C1.base".into()]),
            robots: std::collections::BTreeMap::new(),
            session_token: TOKEN.into(),
            session_expires_at: Instant::now() + Duration::from_mins(1),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).unwrap();
    }
}

fn navigation() -> Request<Body> {
    Request::builder()
        .uri(format!("/?mission={MISSION}"))
        .header("host", "127.0.0.1:5190")
        .header("sec-fetch-site", "none")
        .header("sec-fetch-mode", "navigate")
        .header("sec-fetch-dest", "document")
        .header("sec-fetch-user", "?1")
        .header("cookie", format!("engram_swarm_presentation={TOKEN}"))
        .body(Body::empty())
        .unwrap()
}

fn asset_request(path: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = Request::builder()
        .uri(path)
        .header("host", "127.0.0.1:5190")
        .header("origin", ORIGIN)
        .header("sec-fetch-site", "same-origin");
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    request.body(Body::empty()).unwrap()
}

fn snapshot(fixture: &Fixture) -> PresentationSnapshot {
    let config = fixture.config();
    PresentationSnapshot {
        schema_version: "engram.swarm-demo/presentation.v1".into(),
        time: Some(SimulationTime {
            run_id: config.scope.run_id.clone(),
            epoch: 1,
            tick: 17,
            dt_numerator: 1,
            dt_denominator: 500,
        }),
        scope: Some(config.scope),
        mode: RunMode::Deterministic.into(),
        scene_sha256: fixture.scene_sha256.to_vec(),
        configuration_sha256: vec![0xcd; 32],
        bodies: vec![PresentationBody {
            body_name: "C1.base".into(),
            pose: Some(Pose {
                x_m: -3.0,
                y_m: -2.0,
                z_m: 0.3,
                qw: 1.0,
                ..Pose::default()
            }),
        }],
        mission_phase: MissionPhase::Paused.into(),
        simulated_body_count: 1,
        active_robot_count: 1,
        source_kind: SourceKind::Authored.into(),
        energy_multiplier: 1.0,
        wear_multiplier: 1.0,
        ..PresentationSnapshot::default()
    }
}

#[tokio::test]
async fn credentialed_navigation_reads_html_without_minting_or_renewing_cookie() {
    let fixture = Fixture::new();
    let (app, _publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    let response = app.oneshot(navigation()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"],
        "text/html; charset=utf-8"
    );
    assert!(!response.headers().contains_key("set-cookie"));
    assert!(!response
        .headers()
        .contains_key("access-control-allow-origin"));
    assert_eq!(response.headers()["cache-control"], "no-store");
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body, HTML);
    assert!(!String::from_utf8_lossy(&body).contains(TOKEN));
}

#[tokio::test]
async fn spoofed_navigation_metadata_cannot_bootstrap_anonymous_or_wrong_cookie() {
    let fixture = Fixture::new();
    let (app, _publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    for cookie in [None, Some("engram_swarm_presentation=wrong"),
        Some("engram_swarm_presentation=abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789")] {
        let mut request = navigation();
        request.headers_mut().remove("cookie");
        if let Some(cookie) = cookie { request.headers_mut().insert("cookie", cookie.parse().unwrap()); }
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(!response.headers().contains_key("set-cookie"));
    }
    let mut duplicate = navigation();
    let cookie = duplicate.headers()["cookie"].clone();
    duplicate.headers_mut().append("cookie", cookie);
    assert_eq!(
        app.oneshot(duplicate).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn cross_origin_embeds_fetches_and_header_ambiguity_cannot_mint_session() {
    let fixture = Fixture::new();
    let (app, _publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    for (name, value) in [
        ("sec-fetch-site", "cross-site"),
        ("sec-fetch-site", "same-site"),
        ("sec-fetch-mode", "cors"),
        ("sec-fetch-mode", "no-cors"),
        ("sec-fetch-dest", "iframe"),
        ("sec-fetch-dest", "empty"),
        ("sec-fetch-user", "?0"),
        ("host", "localhost:5190"),
        ("host", "192.0.2.1:5190"),
        ("host", "127.0.0.1:5191"),
        ("origin", "https://example.test"),
        ("authorization", "Bearer worker-token"),
        ("x-engram-role", "operator"),
        ("transfer-encoding", "chunked"),
        ("range", "bytes=0-1"),
        ("content-length", "1"),
    ] {
        let mut request = navigation();
        request.headers_mut().insert(name, value.parse().unwrap());
        let response = app.clone().oneshot(request).await.unwrap();
        assert!(response.status().is_client_error(), "{name}={value}");
        assert!(!response.headers().contains_key("set-cookie"));
        assert!(!response
            .headers()
            .contains_key("access-control-allow-origin"));
    }
    for name in [
        "host",
        "sec-fetch-site",
        "sec-fetch-mode",
        "sec-fetch-dest",
        "sec-fetch-user",
    ] {
        for duplicate in [false, true] {
            let mut request = navigation();
            if duplicate {
                let value = request.headers()[name].clone();
                request.headers_mut().append(name, value);
            } else {
                request.headers_mut().remove(name);
            }
            let response = app.clone().oneshot(request).await.unwrap();
            assert!(
                response.status().is_client_error(),
                "{name}, duplicate={duplicate}"
            );
            assert!(!response.headers().contains_key("set-cookie"));
        }
    }
}

#[tokio::test]
async fn only_exact_mission_get_navigation_qualifies_and_ipv6_is_literal() {
    let fixture = Fixture::new();
    let (app, _publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    for path in [
        "/".into(),
        format!("/?mission={MISSION}&extra=1"),
        format!("/?mission={MISSION}&mission={MISSION}"),
        format!("/?mission=%30{}", &MISSION[1..]),
        "/?mission=01954ec3-1000-7000-8000-000000000005".into(),
        format!("http://127.0.0.1:5190/?mission={MISSION}"),
    ] {
        let mut request = navigation();
        *request.uri_mut() = path.parse().unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert!(response.status().is_client_error(), "{path}");
        assert!(!response.headers().contains_key("set-cookie"));
    }
    for method in ["HEAD", "POST", "OPTIONS"] {
        let mut request = navigation();
        *request.method_mut() = method.parse().unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert!(response.status().is_client_error());
        assert!(!response.headers().contains_key("set-cookie"));
    }
    let mut config = fixture.config();
    config.origin = "http://[::1]:5190".into();
    let (app, _publisher, _revoker) = launch_viewer::open(
        config,
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    let mut request = navigation();
    request
        .headers_mut()
        .insert("host", "[::1]:5190".parse().unwrap());
    request
        .headers_mut()
        .insert("sec-fetch-site", "same-origin".parse().unwrap());
    request
        .headers_mut()
        .insert("origin", "http://[::1]:5190".parse().unwrap());
    assert_eq!(app.oneshot(request).await.unwrap().status(), StatusCode::OK);
}

#[tokio::test]
async fn cookie_opens_only_preloaded_ui_assets_scene_and_original_snapshot() {
    let fixture = Fixture::new();
    let (app, publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    let response = app.clone().oneshot(navigation()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(!response.headers().contains_key("set-cookie"));
    let cookie = format!("engram_swarm_presentation={TOKEN}");
    for value in [None, Some("engram_swarm_presentation=not-a-token")] {
        let response = app
            .clone()
            .oneshot(asset_request("/assets/index-test.js", value))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
    std::fs::write(fixture.root.join("ui/assets/index-test.js"), b"replaced").unwrap();
    let response = app
        .clone()
        .oneshot(asset_request("/assets/index-test.js", Some(&cookie)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["content-type"],
        "text/javascript; charset=utf-8"
    );
    assert!(!response.headers().contains_key("set-cookie"));
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        b"export const fixture = true;\n".as_slice()
    );
    let scene_path = format!(
        "/v0/swarm/assets/{:x}/scene.xml",
        Sha256::digest(std::fs::read(fixture.root.join("scene/scene-package.json")).unwrap())
    );
    let response = app
        .clone()
        .oneshot(asset_request(&scene_path, Some(&cookie)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.into_body().collect().await.unwrap().to_bytes(),
        b"<mujoco><worldbody/></mujoco>".as_slice()
    );
    publisher.publish(snapshot(&fixture)).unwrap();
    let mut response = app
        .oneshot(asset_request(
            &format!("/v0/swarm/missions/{MISSION}/stream"),
            Some(&cookie),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = tokio::time::timeout(Duration::from_secs(2), response.body_mut().frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_data()
        .unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.contains("event: snapshot\n"));
    assert!(text.contains("\"tick\":\"17\""));
    assert!(text.contains("C1.base"));
    assert!(!text.contains(TOKEN));
}

#[tokio::test]
async fn revocation_and_expiry_deny_html_assets_and_stream_without_renewal() {
    let fixture = Fixture::new();
    let cookie = format!("engram_swarm_presentation={TOKEN}");
    for dropped in [false, true] {
        let (app, _publisher, revoker) = launch_viewer::open(
            fixture.config(),
            &fixture.root.join("scene"),
            &fixture.root.join("ui"),
        )
        .unwrap();
        if !dropped {
            revoker.revoke();
        }
        drop(revoker);
        for request in [
            navigation(),
            asset_request("/assets/index-test.js", Some(&cookie)),
            asset_request(
                &format!("/v0/swarm/missions/{MISSION}/stream"),
                Some(&cookie),
            ),
        ] {
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            assert!(!response.headers().contains_key("set-cookie"));
        }
    }
    let mut config = fixture.config();
    config.session_expires_at = Instant::now() + Duration::from_millis(100);
    let deadline = config.session_expires_at;
    let (app, _publisher, _revoker) = launch_viewer::open(
        config,
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    tokio::time::sleep_until(deadline.into()).await;
    assert_eq!(
        app.clone().oneshot(navigation()).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.oneshot(asset_request("/assets/index-test.js", Some(&cookie)))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
}
