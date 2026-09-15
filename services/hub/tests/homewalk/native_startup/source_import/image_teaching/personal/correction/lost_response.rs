//! Installed public SDK retries the exact signed operation after committed response loss.
use super::*;
use crate::native_startup::cold_client::{Forwarder, Relay};
use std::sync::{atomic::AtomicBool, Arc};
use tokio::sync::Mutex;

const CLIENT: &str = r"
import json, sys
from engram.homewalk_client import ImportClientError
from engram.homewalk_image_correction_client import consume_image_correction
credentials = json.load(sys.stdin)
try:
    receipt = consume_image_correction(sys.argv[1], credentials['import_capability'], *sys.argv[2:])
except ImportClientError as error:
    print(json.dumps({'code':error.code, 'status':error.status, 'outcome_unknown':error.outcome_unknown}), file=sys.stderr)
    raise SystemExit(1)
print(json.dumps(receipt.report))
";

async fn invoke(
    f: &PersonalFixture,
    cli: &client::Cli,
    api: &str,
    intent: &HomewalkHumanImageCorrection,
    correction: Uuid,
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut command = std::process::Command::new(cli.installation.0.join("venv/bin/python"));
    command
        .env_clear()
        .current_dir(&cli.installation.0)
        .args(["-c", CLIENT, api])
        .arg(
            Uuid::from_slice(&intent.source_import_id)
                .unwrap()
                .to_string(),
        )
        .arg(
            Uuid::from_slice(&intent.image_assertion_event_id)
                .unwrap()
                .to_string(),
        )
        .arg(correction.to_string());
    let secret = f.capabilities["import"].clone();
    let input = serde_json::to_vec(&json!({"import_capability":secret})).unwrap();
    tokio::task::spawn_blocking(move || client::run_private_command(command, &input, &[&secret]))
        .await
        .unwrap()
}

pub(super) async fn reconcile(
    f: &PersonalFixture,
    cli: &client::Cli,
    process: &Process,
    path: &str,
    intent: &HomewalkHumanImageCorrection,
    correction: Uuid,
) -> (StatusCode, Vec<u8>) {
    let captured = cli
        .installation
        .0
        .join("undelivered-correction-receipt.json");
    let posts = Arc::new(Mutex::new(Vec::new()));
    let forwarder = Forwarder::start(Relay {
        upstream: process.address,
        path: path.to_owned(),
        posts: Arc::clone(&posts),
        drop_success: Arc::new(AtomicBool::new(true)),
        receipt_path: captured.clone(),
    })
    .await;
    let first = invoke(f, cli, &forwarder.base, intent, correction).await;
    assert!(
        !first.0 && first.1.is_empty(),
        "lost response must not expose a success prefix"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&first.2).unwrap()["outcome_unknown"],
        true
    );
    assert_eq!(posts.lock().await.len(), 1, "no automatic retry");
    assert!(
        captured.is_file(),
        "the real receiver must have committed before response loss"
    );
    // A separate client process has only the preexisting signed operation IDs.
    let retry = invoke(f, cli, &forwarder.base, intent, correction).await;
    assert!(
        retry.0 && retry.2.is_empty(),
        "{}",
        String::from_utf8_lossy(&retry.2)
    );
    let actual = std::fs::read(captured).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&retry.1).unwrap(),
        serde_json::from_slice::<Value>(&actual).unwrap()
    );
    assert_eq!(
        *posts.lock().await,
        vec![(path.to_owned(), vec![]), (path.to_owned(), vec![])]
    );
    forwarder.stop().await;
    println!("installed_correction_retry=exact_ids_after_committed_response_loss");
    (StatusCode::OK, actual)
}
