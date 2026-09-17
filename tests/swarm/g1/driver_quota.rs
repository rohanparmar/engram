//! Public driver recovery with an explicitly armed test-only sync fault.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::Path;

use engram_core::demo::{self, gateway_frame::Payload, gateway_reply::Result as Reply};
use engram_hub::mission::MissionStore;
use engram_inspector_api::swarm::{
    driver::NativeMissionDriver,
    gateway::{GatewayClient, GatewayCredentials},
};
use engram_mission::MissionError;
use prost::Message as _;
use serde_json::json;
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

pub fn fill(directory: &Path) {
    for index in 0..4094 {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(directory.join(format!("quota-padding-{index}")))
            .unwrap();
    }
    assert_eq!(std::fs::read_dir(directory).unwrap().count(), 4095);
}

fn arm(directory: &Path, execution: Uuid) -> String {
    let marker = std::env::var("ENGRAM_SWARM_SYNC_FAULT_MARKER").unwrap();
    let metadata = std::fs::metadata(directory).unwrap();
    let mut armed = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&marker)
        .unwrap();
    writeln!(
        armed,
        "{} {} {} {execution}",
        std::process::id(),
        metadata.dev(),
        metadata.ino()
    )
    .unwrap();
    armed.sync_all().unwrap();
    marker
}

pub async fn check(
    delivery: &mut NativeMissionDriver,
    owner: &mut MissionStore<'_>,
    admin: &tokio_postgres::Client,
    directory: &Path,
    credentials: &GatewayCredentials,
    execution: Uuid,
) {
    let marker = arm(directory, execution);
    assert!(matches!(
        delivery.poll(owner).await,
        Err(MissionError::InvalidStoredState)
    ));
    let fired: serde_json::Value =
        serde_json::from_slice(&std::fs::read(format!("{marker}.fired")).unwrap()).unwrap();
    assert!(
        !Path::new(&marker).exists(),
        "fault must be consumed exactly once"
    );
    let original_path = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "pb"))
        .unwrap();
    let original = std::fs::read(&original_path).unwrap();
    let event = engram_core::proto::EventEnvelope::decode(original.as_slice()).unwrap();
    let event_id = Uuid::from_slice(&event.event_id).unwrap();
    assert_eq!(std::fs::read_dir(directory).unwrap().count(), 4096);
    assert!(admin
        .query_opt(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&event_id]
        )
        .await
        .unwrap()
        .is_none());

    // Generate another real native report without another command admission.
    let (mut native, _) = GatewayClient::connect(credentials).await.unwrap();
    native
        .request(Payload::Cancel(demo::GatewayCancel {
            execution_id: execution.as_bytes().to_vec(),
        }))
        .await
        .unwrap();
    let reconciled = native
        .request(Payload::Reconcile(demo::GatewayReconcile {
            execution_ids: vec![execution.as_bytes().to_vec()],
        }))
        .await
        .unwrap();
    let Some(Reply::Reports(reports)) = reconciled.result else {
        panic!("missing native reports")
    };
    assert!(
        reports.reports.len() >= 2,
        "quota retry needs a later real report"
    );
    let retry = delivery.poll(owner).await;
    let count = std::fs::read_dir(directory).unwrap().count();
    let retained: Vec<u8> = admin
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&event_id],
        )
        .await
        .unwrap()
        .get(0);
    let evidence = std::env::var("ENGRAM_SWARM_EVIDENCE_DIR").unwrap();
    std::fs::write(Path::new(&evidence).join("quota-original.pb"), &original).unwrap();
    std::fs::write(
        Path::new(&evidence).join("quota-recovery.json"),
        serde_json::to_vec_pretty(&json!({
            "fault": fired, "before_files":4095, "after_failure_files":4096,
            "after_retry_files":count, "retry_error":retry.as_ref().err().map(|e| format!("{e:?}")),
            "event_id":event_id, "original_sha256":format!("{:x}", Sha256::digest(&original)),
            "admitted_sha256":format!("{:x}", Sha256::digest(&retained)),
            "native_report_count":reports.reports.len(), "execution_id":execution,
            "injected_failure":true
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        retained, original,
        "recovery must admit the original signed Event bytes"
    );
    assert_eq!(std::fs::read(&original_path).unwrap(), original);
    assert_eq!(
        count, 4096,
        "a surviving file must remain charged after a sync failure"
    );
    assert!(matches!(retry, Err(MissionError::ResponseBudgetExceeded)));
}
