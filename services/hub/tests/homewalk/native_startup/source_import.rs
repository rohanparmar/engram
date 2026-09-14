//! Actual configured process and installed CLI; synthetic original aa9 material.

use super::client::{install_cli, inventory, remote_refusal};
use super::cold_client::{Forwarder, Relay};
use super::{fixture, material, setup, Process, StartupFiles};
use crate::source_import::{inputs, request};
use engram_core::proto::{HomewalkSourceImportPhase as Phase, HomewalkSourceImportReceipt, Scope};
use prost::Message;
use serde_json::json;
use std::sync::{atomic::AtomicBool, Arc};
use tokio::sync::Mutex;
use uuid::Uuid;

const PATH: &str = "/v1/homewalk/source-imports";
const KEY: &str = "installed-source-only-permanent-key";

#[path = "source_import/evidence.rs"]
mod evidence;
#[path = "source_import/image_teaching.rs"]
mod image_teaching;
#[path = "source_import/original.rs"]
mod original;

async fn configuration(all: &serde_json::Value, prepared: &fixture::Prepared) -> StartupFiles {
    let mut files = StartupFiles::new(all, prepared).await;
    let mut body = files.receiving();
    body["contract_version"] = "engram.local-homewalk-receiving/v2".into();
    body["aa9_source_verification"] = true.into();
    files.set_receiving(&body);
    files
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured Hub and installed CLI through disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered lost response, cold restart and revocation acceptance"
)]
async fn source_only_installed_client_reconciles_after_cold_receiver_restart() {
    installed_client_reconcile(inputs(), false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "original producer bytes with synthetic authority through configured Hub and installed CLI"]
async fn original_2271d48_installed_client_reconciles_after_cold_receiver_restart() {
    installed_client_reconcile(original::inputs(), true).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered lost response, cold restart and revocation acceptance"
)]
async fn installed_client_reconcile(all: serde_json::Value, original_capture: bool) {
    let cli = tokio::task::spawn_blocking(install_cli).await.unwrap();
    let mut prepared = fixture::prepare_source_inputs(&all).await;
    let files = if original_capture {
        original::configuration(&all, &mut prepared).await
    } else {
        configuration(&all, &prepared).await
    };
    let command =
        request(&all, prepared.request.source_verification_event_id.clone()).encode_to_vec();
    std::fs::write(&cli.command, &command).unwrap();
    let context = fixture::context(&all);
    std::fs::write(
        &cli.scope,
        Scope {
            tenant_id: context.tenant_id().as_bytes().to_vec(),
            site_id: context.site_id().as_bytes().to_vec(),
            purpose: context.purpose().into(),
            privacy_class: context.privacy_class() as i32,
            ..Scope::default()
        }
        .encode_to_vec(),
    )
    .unwrap();
    let secret = prepared.grants[2].secret().expose_header();
    let grant = prepared.grants[2].grant_id();
    let fixture::Prepared {
        store,
        journal,
        directory: _originals,
        ..
    } = prepared;
    drop((store, journal));
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut process = Process::start(files.command());
    let first_pid = process.child.id();
    let oracle = cli.installation.0.join("undelivered-source-receipt.pb");
    let posts = Arc::new(Mutex::new(Vec::new()));
    let forwarder = Forwarder::start(Relay {
        upstream: process.address,
        path: PATH.into(),
        posts: Arc::clone(&posts),
        drop_success: Arc::new(AtomicBool::new(true)),
        receipt_path: oracle.clone(),
    })
    .await;
    let lost = cli
        .invoke_operation(&forwarder.base, &secret, None, KEY, "source-submit")
        .await;
    assert!(!lost.0 && lost.1.is_empty());
    let error: serde_json::Value = serde_json::from_slice(&lost.2).unwrap();
    assert_eq!(error["error"]["outcome_unknown"], true);
    assert_eq!(*posts.lock().await, vec![(KEY.into(), command.clone())]);
    let undelivered = std::fs::read(oracle).unwrap();
    let receipt = HomewalkSourceImportReceipt::decode(undelivered.as_slice()).unwrap();
    assert_eq!(receipt.phase, Phase::SourceVerified as i32);
    forwarder.stop().await;
    files.assert_redacted(&process.stop());
    let after_import = inventory(&admin).await;
    let mut process = Process::start(files.command());
    assert_ne!(first_pid, process.child.id());
    let base = format!("http://{}", process.address);
    let repeated = cli
        .invoke_operation(&base, &secret, None, KEY, "source-submit")
        .await;
    assert!(repeated.0 && repeated.2.is_empty(), "{repeated:?}");
    assert_eq!(repeated.1, undelivered);
    // The caller derives the ID only from the response it actually receives.
    let delivered = HomewalkSourceImportReceipt::decode(repeated.1.as_slice()).unwrap();
    let id = Uuid::from_slice(&delivered.import_id).unwrap();
    let read = cli
        .invoke_operation(&base, &secret, Some(id), KEY, "source-receipt")
        .await;
    assert!(read.0 && read.2.is_empty());
    assert_eq!(read.1, repeated.1);
    let status = cli
        .invoke_operation(&base, &secret, Some(id), KEY, "source-status")
        .await;
    assert!(status.0 && status.2.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&status.1).unwrap(),
        json!({
            "import_id": id.to_string(), "phase": Phase::SourceVerified.as_str_name(),
            "receipt_revision": delivered.receipt_revision.to_string(), "failure": null,
            "counts": {"accepted_event_ids": delivered.accepted_event_ids.len(),
                "verified_evidence_ids": delivered.verified_evidence_ids.len()}
        })
    );
    assert_eq!(inventory(&admin).await, after_import);
    let mut owner = fixture::reopen(&all).await;
    owner.revoke(grant).await.unwrap();
    drop(owner);
    let after_revoke = inventory(&admin).await;
    for (operation, import) in [("source-submit", None), ("source-receipt", Some(id))] {
        remote_refusal(
            &cli.invoke_operation(&base, &secret, import, KEY, operation)
                .await,
            403,
        );
    }
    assert_eq!(inventory(&admin).await, after_revoke);
    files.assert_redacted(&process.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured binary through disposable PostgreSQL"]
async fn source_only_startup_refuses_legacy_and_mixed_native_profiles() {
    let all = inputs();
    let prepared = fixture::prepare_source_inputs(&all).await;
    let mut files = StartupFiles::new(&all, &prepared).await;
    files.assert_rejected(files.command());
    let mut body = files.receiving();
    body["contract_version"] = "engram.local-homewalk-receiving/v2".into();
    body["aa9_source_verification"] = true.into();
    let correct = body.clone();
    let original = fixture::fixture();
    body["native_import"]["consent_authority"] = material::pin(
        &files.root,
        "legacy-authority.json",
        original["authority_profile_utf8"]
            .as_str()
            .unwrap()
            .as_bytes(),
    );
    files.set_receiving(&body);
    files.assert_rejected(files.command());
    files.set_receiving(&correct);
    let mut process = Process::start(files.command());
    assert_eq!(
        process.unauthenticated_post(PATH).await,
        axum::http::StatusCode::FORBIDDEN
    );
    files.assert_redacted(&process.stop());
}
