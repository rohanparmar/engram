//! Actual built UI/imported asset bytes over owned TCP; no browser/GPU/native claim.

use std::net::SocketAddr;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use super::*;

struct Server(tokio::task::JoinHandle<()>);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn exchange(address: SocketAddr, path: &str, headers: &str) -> (String, Vec<u8>) {
    tokio::time::timeout(Duration::from_secs(5), async {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream
            .write_all(
                format!(
                    "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n{headers}\r\n"
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let mut raw = Vec::new();
        stream
            .take(9 * 1024 * 1024)
            .read_to_end(&mut raw)
            .await
            .unwrap();
        assert!(raw.len() < 9 * 1024 * 1024);
        let boundary = raw
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap();
        let head = String::from_utf8(raw[..boundary].to_vec()).unwrap();
        let bytes = raw[boundary + 4..].to_vec();
        let declared = head
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length: ")
                    .map(str::to_owned)
            })
            .unwrap();
        assert_eq!(declared.parse::<usize>().unwrap(), bytes.len());
        assert!(!head.to_ascii_lowercase().contains("transfer-encoding:"));
        (head, bytes)
    })
    .await
    .expect("bounded actual HTTP exchange")
}

#[tokio::test]
#[ignore = "run tests/swarm/launch_viewer/run.py after the offline UI build"]
async fn built_ui_and_imported_authored_assets_roundtrip_over_same_origin_tcp() {
    let fixture = Fixture::new();
    let imported = PathBuf::from(std::env::var_os("ENGRAM_SWARM_LAUNCH_VIEWER_IMPORT").unwrap());
    let built = PathBuf::from(std::env::var_os("ENGRAM_SWARM_LAUNCH_VIEWER_DIST").unwrap());
    let output = PathBuf::from(std::env::var_os("ENGRAM_SWARM_LAUNCH_VIEWER_EVIDENCE").unwrap());
    let manifest = std::fs::read(imported.join("scene-package.json")).unwrap();
    let hash = format!("{:x}", Sha256::digest(&manifest));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let mut config = fixture.config();
    config.origin = format!("http://{address}");
    config.scene_sha256 = Sha256::digest(&manifest).into();
    let (app, _publisher, revoker) = launch_viewer::open(config, &imported, &built).unwrap();
    let mut server = Server(tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    }));
    let nav = "Sec-Fetch-Site: none\r\nSec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\nSec-Fetch-User: ?1\r\n";
    let (anonymous, _) = exchange(address, &format!("/?mission={MISSION}"), nav).await;
    assert!(anonymous.starts_with("HTTP/1.1 403"));
    assert!(!anonymous.contains("set-cookie:"));
    let cookie = format!("engram_swarm_presentation={TOKEN}");
    let nav = format!("Cookie: {cookie}\r\n{nav}");
    let (head, html) = exchange(address, &format!("/?mission={MISSION}"), &nav).await;
    assert!(head.starts_with("HTTP/1.1 200"));
    assert_eq!(html, std::fs::read(built.join("index.html")).unwrap());
    assert!(!String::from_utf8_lossy(&html).contains(TOKEN));
    assert!(!head.contains("set-cookie:"));
    let public =
        format!("Cookie: {cookie}\r\nSec-Fetch-Site: same-origin\r\nOrigin: http://{address}\r\n");
    let mut receipts =
        vec![json!({"path":"/","sha256":format!("{:x}",Sha256::digest(&html)),"bytes":html.len()})];
    for entry in std::fs::read_dir(built.join("assets")).unwrap() {
        let file = entry.unwrap().path();
        let path = format!("/assets/{}", file.file_name().unwrap().to_str().unwrap());
        let (head, bytes) = exchange(address, &path, &public).await;
        assert!(head.starts_with("HTTP/1.1 200"));
        assert!(head.contains("cache-control: no-store"));
        assert!(!head.contains("set-cookie:"));
        assert_eq!(bytes, std::fs::read(&file).unwrap());
        receipts.push(json!({"path":path,"sha256":format!("{:x}",Sha256::digest(&bytes)),"bytes":bytes.len()}));
    }
    let index: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    for entry in index["assets"].as_array().unwrap() {
        let relative = entry["path"].as_str().unwrap();
        let path = format!("/v0/swarm/assets/{hash}/{relative}");
        let (head, bytes) = exchange(address, &path, &public).await;
        assert!(head.starts_with("HTTP/1.1 200"));
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            entry["sha256"].as_str().unwrap()
        );
        receipts.push(json!({"path":path,"sha256":format!("{:x}",Sha256::digest(&bytes)),"bytes":bytes.len()}));
    }
    revoker.revoke();
    assert!(exchange(address, &format!("/?mission={MISSION}"), &nav)
        .await
        .0
        .starts_with("HTTP/1.1 403"));
    server.0.abort();
    assert!(tokio::time::timeout(Duration::from_secs(2), &mut server.0)
        .await
        .unwrap()
        .unwrap_err()
        .is_cancelled());
    std::fs::write(
        output.join("http-byte-receipts.json"),
        serde_json::to_vec_pretty(&receipts).unwrap(),
    )
    .unwrap();
    println!(
        "Actual built same-origin HTTP: {} immutable byte responses; no GPU/native/model claim",
        receipts.len()
    );
}
