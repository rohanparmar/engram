//! Fresh installed evidence CLI consumes a cold configured owner, never private reads.
use super::*;
use engram_core::proto::{EngramErrorCode, EvidenceReference, HomewalkFailureReason};
use engram_hub::homewalk::admission::{CapabilityKind, SourceRole};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

struct EvidenceCli {
    executable: PathBuf,
    scope: PathBuf,
    reference: HomewalkSourceImportReceipt,
    event: Uuid,
    credentials: [String; 2],
}
impl EvidenceCli {
    async fn read(&self, base: &str, output: &Path) -> (bool, Vec<u8>, Vec<u8>) {
        let mut command = Command::new(&self.executable);
        command
            .env_clear()
            .current_dir(output.parent().unwrap())
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .args(["mcap", "--api", base, "--scope"])
            .arg(&self.scope)
            .args([
                "--import",
                &Uuid::from_slice(&self.reference.import_id)
                    .unwrap()
                    .to_string(),
                "--event",
                &self.event.to_string(),
                "--ordinal",
                "0",
                "--request-sha256",
            ])
            .arg(crate::source_import::hex(&self.reference.request_sha256))
            .arg("--output")
            .arg(output);
        let secrets = self.credentials.clone();
        let input = serde_json::to_vec(
            &json!({"memory_capability":secrets[0],"evidence_capability":secrets[1]}),
        )
        .unwrap();
        tokio::task::spawn_blocking(move || {
            super::super::client::run_private_command(command, &input, &[&secrets[0], &secrets[1]])
        })
        .await
        .unwrap()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual configured Hub and installed CLI through disposable PostgreSQL"]
#[allow(
    clippy::too_many_lines,
    reason = "ordered installed-client cold restart and refusal acceptance"
)]
async fn source_only_installed_evidence_reads_after_cold_restart_and_refuses_missing_or_revoked() {
    installed_evidence_reads(inputs(), false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "original producer evidence with synthetic authority through configured Hub and installed CLI"]
async fn original_2271d48_installed_evidence_survives_restart_and_refuses_missing_or_revoked() {
    installed_evidence_reads(super::original::inputs(), true).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered original evidence cold read and refusal acceptance"
)]
async fn installed_evidence_reads(all: serde_json::Value, original_capture: bool) {
    let cli = tokio::task::spawn_blocking(install_cli).await.unwrap();
    let topic = if original_capture {
        "/homewalk/v2/rgb"
    } else {
        "/camera/front/raw"
    };
    let expected_messages = if original_capture { 7 } else { 2 };
    let mut prepared = fixture::prepare_source_inputs_with_reference(
        &all,
        Some(EvidenceReference {
            channel_or_topic: topic.into(),
            ..Default::default()
        }),
    )
    .await;
    let memory = prepared
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::MemoryRead,
            Duration::from_mins(5),
        )
        .await
        .unwrap();
    let evidence = prepared
        .store
        .issue(
            fixture::id(&all["source_actors"]["bridge"]),
            SourceRole::Bridge,
            CapabilityKind::EvidenceRead,
            Duration::from_mins(5),
        )
        .await
        .unwrap();
    let files = if original_capture {
        super::original::configuration(&all, &mut prepared).await
    } else {
        configuration(&all, &prepared).await
    };
    let manifest = files.mcap_manifest(&prepared);
    let command = request(&all, prepared.request.source_verification_event_id.clone());
    let event = Uuid::from_slice(&command.source_evidence[0].event_id).unwrap();
    std::fs::write(&cli.command, command.encode_to_vec()).unwrap();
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
    let import_secret = prepared.grants[2].secret().expose_header();
    drop((prepared.store, prepared.journal));
    let startup = || {
        let mut command = files.command();
        command
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST", &manifest)
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &files.root)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "source-only-explicit-synthetic-catalog",
            );
        command
    };
    let mut process = Process::start(startup());
    let old_pid = process.child.id();
    let result = cli
        .invoke_operation(
            &format!("http://{}", process.address),
            &import_secret,
            None,
            KEY,
            "source-submit",
        )
        .await;
    assert!(result.0 && result.2.is_empty(), "{result:?}");
    let receipt = HomewalkSourceImportReceipt::decode(result.1.as_slice()).unwrap();
    assert_eq!(
        receipt.phase,
        Phase::SourceVerified as i32,
        "{:?}",
        receipt.failure
    );
    let reader = EvidenceCli {
        executable: cli.installation.0.join("venv/bin/engram-evidence"),
        scope: cli.scope.clone(),
        reference: receipt,
        event,
        credentials: [
            memory.secret().expose_header(),
            evidence.secret().expose_header(),
        ],
    };
    files.assert_redacted(&process.stop());
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let retained = inventory(&admin).await;
    let mut process = Process::start(startup());
    assert_ne!(old_pid, process.child.id());
    let base = format!("http://{}", process.address);
    let output = cli.installation.0.join("selected.mcap");
    let result = reader.read(&base, &output).await;
    assert!(result.0 && result.2.is_empty(), "{result:?}");
    let report: serde_json::Value = serde_json::from_slice(&result.1).unwrap();
    assert_eq!(report["event_id"], event.to_string());
    assert_eq!(
        report["messages"].as_array().unwrap().len(),
        expected_messages
    );
    let raw = std::fs::read(&output).unwrap();
    assert_eq!(
        report["projection_sha256"],
        format!("{:x}", Sha256::digest(&raw))
    );
    let mut limits = crate::native_mcap_members::index_limits();
    if original_capture {
        limits.max_file_bytes = 67_108_864;
        limits.max_record_bytes = 67_108_864;
        limits.max_schema_bytes = 16_777_216;
        limits.max_decoded_chunk_bytes = 67_108_864;
        limits.max_total_decoded_chunk_bytes = 67_108_864;
        limits.max_message_bytes = 67_108_864;
    }
    let indexed = engram_mcap_adapter::index_bytes(&raw, None, &limits).unwrap();
    assert_eq!(indexed.messages.len(), expected_messages);
    assert_eq!(indexed.channels.len(), 1);
    assert_eq!(indexed.channels[0].topic, topic);
    assert_eq!(inventory(&admin).await, retained);
    let original = files.root.join("document-10.bin");
    let held = files.root.join("held-original.mcap");
    std::fs::rename(&original, &held).unwrap();
    let missing_output = cli.installation.0.join("missing.mcap");
    let missing = reader.read(&base, &missing_output).await;
    std::fs::rename(&held, &original).unwrap();
    assert!(!missing.0 && missing.1.is_empty() && !missing_output.exists());
    let error: serde_json::Value = serde_json::from_slice(&missing.2).unwrap();
    assert_eq!(error["error"]["code"], "REMOTE_FAILURE");
    assert_eq!(error["error"]["status"], 503);
    let restored = cli.installation.0.join("restored.mcap");
    let result = reader.read(&base, &restored).await;
    assert!(result.0 && result.2.is_empty(), "{result:?}");
    assert_eq!(std::fs::read(&restored).unwrap(), raw);
    let original_bytes = std::fs::read(&original).unwrap();
    let mut changed_bytes = original_bytes.clone();
    changed_bytes[0] ^= 1;
    std::fs::write(&original, changed_bytes).unwrap();
    let corrupt_output = cli.installation.0.join("corrupt.mcap");
    let corrupt = reader.read(&base, &corrupt_output).await;
    std::fs::write(&original, original_bytes).unwrap();
    remote_refusal(&corrupt, 403);
    let error: serde_json::Value = serde_json::from_slice(&corrupt.2).unwrap();
    assert_eq!(
        error["error"]["failure"]["code"],
        EngramErrorCode::Unauthorized as i32
    );
    assert_eq!(
        error["error"]["failure"]["reason"],
        HomewalkFailureReason::UntrustedSource as i32
    );
    assert!(!corrupt_output.exists());
    assert_eq!(inventory(&admin).await, retained);
    if original_capture {
        super::original::withdraw_current(&files, &all).await;
        // Import and evidence capabilities remain live. Current participant
        // withdrawal alone must deny both a fresh read and exact import retry.
        remote_refusal(
            &cli.invoke_operation(&base, &import_secret, None, KEY, "source-submit")
                .await,
            403,
        );
    } else {
        let mut revoker = fixture::reopen(&all).await;
        revoker.revoke(evidence.grant_id()).await.unwrap();
        drop(revoker);
    }
    let after_revoke = inventory(&admin).await;
    let denied = cli.installation.0.join("denied.mcap");
    remote_refusal(&reader.read(&base, &denied).await, 403);
    assert!(!denied.exists());
    assert_eq!(inventory(&admin).await, after_revoke);
    files.assert_redacted(&process.stop());
    drop(prepared.directory);
}
