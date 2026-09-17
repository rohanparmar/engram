use std::os::unix::fs::symlink;

use super::*;

fn refuses(fixture: &Fixture) {
    assert!(launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui")
    )
    .is_err());
}

#[test]
fn missing_empty_oversized_ui_and_wrong_import_hash_refuse_before_routing() {
    for file in ["ui/index.html", "ui/assets/index-test.js"] {
        let fixture = Fixture::new();
        std::fs::remove_file(fixture.root.join(file)).unwrap();
        refuses(&fixture);
    }
    let fixture = Fixture::new();
    std::fs::write(fixture.root.join("ui/index.html"), []).unwrap();
    refuses(&fixture);
    for (file, size) in [
        ("ui/index.html", 256 * 1024 + 1),
        ("ui/assets/index-test.js", 8 * 1024 * 1024 + 1),
    ] {
        let fixture = Fixture::new();
        std::fs::File::create(fixture.root.join(file))
            .unwrap()
            .set_len(size)
            .unwrap();
        refuses(&fixture);
    }
    let fixture = Fixture::new();
    let mut config = fixture.config();
    config.scene_sha256[0] ^= 1;
    assert!(launch_viewer::open(
        config,
        &fixture.root.join("scene"),
        &fixture.root.join("ui")
    )
    .is_err());
}

#[test]
fn nofollow_regular_file_reader_rejects_symlinks_and_fifo_without_opening_them() {
    for file in ["ui/index.html", "ui/assets/index-test.js"] {
        let fixture = Fixture::new();
        std::fs::remove_file(fixture.root.join(file)).unwrap();
        symlink(
            fixture.root.join("scene/RIGHTS.txt"),
            fixture.root.join(file),
        )
        .unwrap();
        refuses(&fixture);
    }
    let fixture = Fixture::new();
    std::fs::rename(
        fixture.root.join("ui/assets"),
        fixture.root.join("elsewhere"),
    )
    .unwrap();
    symlink(
        fixture.root.join("elsewhere"),
        fixture.root.join("ui/assets"),
    )
    .unwrap();
    refuses(&fixture);
    let fixture = Fixture::new();
    symlink(fixture.root.join("ui"), fixture.root.join("linked-ui")).unwrap();
    assert!(launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("linked-ui")
    )
    .is_err());
    let fixture = Fixture::new();
    let path = fixture.root.join("ui/assets/index-test.js");
    std::fs::remove_file(&path).unwrap();
    let mut child = std::process::Command::new("mkfifo")
        .arg(&path)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                assert!(status.success());
                break;
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("owned mkfifo failed or timed out: {result:?}");
            }
        }
    }
    let started = Instant::now();
    refuses(&fixture);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn ui_inventory_is_flat_allowlisted_and_bounded_in_count_and_total_bytes() {
    for name in ["debug.js.map", "token.json", "subdirectory"] {
        let fixture = Fixture::new();
        std::fs::write(fixture.root.join("ui/assets").join(name), b"fixture").unwrap();
        refuses(&fixture);
    }
    let fixture = Fixture::new();
    for i in 0..64 {
        std::fs::write(
            fixture.root.join("ui/assets").join(format!("part-{i}.js")),
            [],
        )
        .unwrap();
    }
    refuses(&fixture);
    let fixture = Fixture::new();
    for i in 0..5 {
        std::fs::File::create(fixture.root.join("ui/assets").join(format!("part-{i}.js")))
            .unwrap()
            .set_len(7 * 1024 * 1024)
            .unwrap();
    }
    refuses(&fixture);
}

#[tokio::test]
async fn ui_routes_cannot_read_unindexed_files_queries_or_traversal_aliases() {
    let fixture = Fixture::new();
    let (app, _publisher, _revoker) = launch_viewer::open(
        fixture.config(),
        &fixture.root.join("scene"),
        &fixture.root.join("ui"),
    )
    .unwrap();
    let cookie = format!("engram_swarm_presentation={TOKEN}");
    for path in [
        "/assets/no-such.js",
        "/assets/index-test.js?token=anything",
        "/assets/../index.html",
        "/assets/%2e%2e/index.html",
        "/assets/%69ndex-test.js",
        "/assets/nested/index-test.js",
        "/assets//index-test.js",
        "/assets/index-test.js.map",
    ] {
        let response = app
            .clone()
            .oneshot(asset_request(path, Some(&cookie)))
            .await
            .unwrap();
        assert!(response.status().is_client_error(), "{path}");
        assert!(!response.headers().contains_key("set-cookie"));
    }
}

#[tokio::test]
async fn merge_preserves_separate_mission_routes_auth_headers_and_fallback() {
    use axum::routing::{get, post};
    use axum::Router;
    for reverse in [false, true] {
        let fixture = Fixture::new();
        let (viewer, _publisher, _revoker) = launch_viewer::open(
            fixture.config(),
            &fixture.root.join("scene"),
            &fixture.root.join("ui"),
        )
        .unwrap();
        // These sentinels prove route/layer composition, not MissionStore admission.
        let mission = Router::new()
            .route("/v0/swarm/missions/{id}/context", get(mission_probe))
            .route(
                "/v0/swarm/missions/{id}/skills:request",
                post(mission_probe),
            )
            .fallback(|| async { StatusCode::IM_A_TEAPOT });
        let app = if reverse {
            mission.merge(viewer)
        } else {
            viewer.merge(mission)
        };
        for (method, path) in [("GET", "context"), ("POST", "skills:request")] {
            let request = Request::builder()
                .method(method)
                .uri(format!("/v0/swarm/missions/{MISSION}/{path}"))
                .header("authorization", "Bearer synthetic-worker-role")
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::NO_CONTENT);
            assert!(!response.headers().contains_key("set-cookie"));
        }
        assert_eq!(
            app.clone().oneshot(navigation()).await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(
            app.oneshot(
                Request::builder()
                    .uri("/not-found")
                    .body(Body::empty())
                    .unwrap()
            )
            .await
            .unwrap()
            .status(),
            StatusCode::IM_A_TEAPOT
        );
    }
}

async fn mission_probe(request: Request<Body>) -> StatusCode {
    assert_eq!(
        request.headers()["authorization"],
        "Bearer synthetic-worker-role"
    );
    assert!(!request.headers().contains_key("cookie"));
    StatusCode::NO_CONTENT
}
