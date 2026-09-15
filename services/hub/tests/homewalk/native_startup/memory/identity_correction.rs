//! Installed SDK and actual configured receiver; synthetic native capture inputs.
use super::*;
use crate::native_startup::cold_client::{Forwarder, Relay};
use engram_core::proto::{HomewalkEntityMapping, HomewalkReviewDecision, Scope};
use std::sync::{atomic::AtomicBool, Arc};
use tokio::sync::Mutex;

const CLIENT: &str = r"
import json, sys
from engram.homewalk_client import ImportClientError
from engram.homewalk_identity_client import consume_native_identity_review
inputs = json.load(sys.stdin)
try:
    receipt = consume_native_identity_review(
        sys.argv[1], inputs['capability'], inputs['import_id'], inputs['review_id'],
        bytes(inputs['review_wire']), previous_mapping_wire=bytes(inputs['previous_wire']))
except ImportClientError as error:
    print(json.dumps({'code':error.code, 'status':error.status, 'outcome_unknown':error.outcome_unknown}), file=sys.stderr)
    raise SystemExit(1)
sys.stdout.buffer.write(receipt.original_wire)
";

async fn invoke(
    cli: &client::Cli,
    base: &str,
    input: &[u8],
    secret: &str,
) -> (bool, Vec<u8>, Vec<u8>) {
    let mut command = Command::new(cli.installation.0.join("venv/bin/python"));
    command
        .env_clear()
        .current_dir(&cli.installation.0)
        .args(["-c", CLIENT, base]);
    let (input, secret) = (input.to_vec(), secret.to_owned());
    tokio::task::spawn_blocking(move || client::run_private_command(command, &input, &[&secret]))
        .await
        .unwrap()
}

async fn admit_review(process: &Process, secret: &str, signed: &[u8], review: Uuid) {
    let client: Client<_, Body> = Client::builder(TokioExecutor::new()).build_http();
    let request = Request::post(format!("http://{}/v1/homewalk/reviews", process.address))
        .header("X-Engram-Review-Capability", secret)
        .header(
            "X-Engram-Homewalk-Contract",
            "engram.homewalk-source-admission/v1",
        )
        .header("Content-Type", "application/x-protobuf")
        .body(Body::from(signed.to_vec()))
        .unwrap();
    tokio::time::timeout(Duration::from_secs(35), async {
        let response = client.request(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let raw = to_bytes(Body::new(response.into_body()), 4096)
            .await
            .unwrap();
        let receipt: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(receipt["eventId"], review.to_string());
        assert_eq!(receipt["disposition"], "ACCEPTED");
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "installed SDK and real receiver binary against dedicated disposable PostgreSQL"]
async fn native_identity_sdk_reconciles_after_committed_loss_and_receiver_restart() {
    Box::pin(journey(false, false)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual database process restart requires a single-selector owned container and volume"]
async fn native_identity_sdk_reconciles_after_committed_loss_and_database_restart() {
    Box::pin(journey(true, false)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "actual database process restart requires a single-selector owned container and volume"]
async fn native_identity_corrected_same_sdk_reconciles_after_committed_loss_and_database_restart() {
    Box::pin(journey(true, true)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "keep committed loss, installed callers and actual cold receiver in one ordered acceptance"
)]
async fn journey(restart_database: bool, corrected_same: bool) {
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let pending = if corrected_same {
        native_mapping::current_identity::correction::same::prepared_same()
            .await
            .0
    } else {
        native_mapping::current_identity::correction::prepared_correction().await
    };
    let (all, run, original) = (pending.all, pending.run, pending.original);
    let configuration =
        StartupFiles::from_material(&all, &run.directory.0, &run.document_manifest).await;
    let writer = writer(&all, &configuration.root);
    // Both capture Events select the same retained MCAP object at different frames.
    let catalog = catalog(&configuration, &fixture::request_and_payloads(&all).0);
    let command = || {
        let mut command = configuration.command();
        command
            .env(WRITER_FILE, writer["path"].as_str().unwrap())
            .env(WRITER_SHA, writer["sha256"].as_str().unwrap())
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST",
                catalog["path"].as_str().unwrap(),
            )
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &configuration.root)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "explicit-synthetic-native-writer-catalog-capability",
            );
        command
    };
    drop((run.owner, run.store));
    let mut process = Process::start(command());
    admit_review(
        &process,
        &run.grants[3].secret().expose_header(),
        &pending.signed_review,
        pending.correction_id,
    )
    .await;
    let import = Uuid::from_slice(&original.import_id).unwrap();
    let secret = run.grants[2].secret().expose_header();
    let input = serde_json::to_vec(&json!({
        "capability":secret, "import_id":import, "review_id":pending.correction_id,
        "review_wire":pending.review.encode_to_vec(),
        "previous_wire":original.entity_mappings[0].encode_to_vec()
    }))
    .unwrap();
    let path = format!(
        "/v2/homewalk/imports/{import}/identity-reviews/{}",
        pending.correction_id
    );
    let captured = cli.installation.0.join("undelivered-native-identity.pb");
    let posts = Arc::new(Mutex::new(Vec::new()));
    let forwarder = Forwarder::start(Relay {
        upstream: process.address,
        path: path.clone(),
        posts: Arc::clone(&posts),
        drop_success: Arc::new(AtomicBool::new(true)),
        receipt_path: captured.clone(),
    })
    .await;
    let lost = invoke(&cli, &forwarder.base, &input, &secret).await;
    assert!(
        !lost.0 && lost.1.is_empty(),
        "lost POST must expose no success bytes"
    );
    let error: Value = serde_json::from_slice(&lost.2).unwrap_or_else(|_| {
        panic!(
            "SDK must return a typed refusal: {}",
            String::from_utf8_lossy(&lost.2)
        )
    });
    assert_eq!(error["outcome_unknown"], true);
    assert_eq!(posts.lock().await.len(), 1, "no automatic retry");
    let exact = std::fs::read(captured).expect("real receiver committed before response loss");
    let mapping = HomewalkEntityMapping::decode(exact.as_slice()).unwrap();
    assert_eq!(
        mapping.resolution,
        if corrected_same {
            HomewalkReviewDecision::ConfirmSame
        } else {
            HomewalkReviewDecision::Unresolved
        } as i32
    );
    assert_eq!(
        mapping.observed_entity_id,
        original.entity_mappings[0].observed_entity_id
    );
    assert_eq!(
        mapping.supersedes_mapping_receipt_event_id,
        original.entity_mappings[0].mapping_receipt_event_id
    );
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let committed = client::inventory(&admin).await;
    let retry = invoke(&cli, &forwarder.base, &input, &secret).await;
    assert!(
        retry.0 && retry.2.is_empty(),
        "{}",
        String::from_utf8_lossy(&retry.2)
    );
    assert_eq!(retry.1, exact);
    assert_eq!(
        *posts.lock().await,
        vec![(path.clone(), vec![]), (path, vec![])]
    );
    assert_eq!(client::inventory(&admin).await, committed);
    forwarder.stop().await;
    let prior_pid = process.child.id();
    configuration.assert_redacted(&process.stop());
    if restart_database {
        admin = crate::native_startup::cold_client::restart_owned_database(admin).await;
    }
    let mut restarted = Process::start(command());
    assert_ne!(restarted.child.id(), prior_pid);
    let base = format!("http://{}", restarted.address);
    let cold = invoke(&cli, &base, &input, &secret).await;
    assert!(
        cold.0 && cold.2.is_empty(),
        "{}",
        String::from_utf8_lossy(&cold.2)
    );
    assert_eq!(cold.1, exact);
    assert_eq!(client::inventory(&admin).await, committed);
    std::fs::write(&cli.command, run.request.encode_to_vec()).unwrap();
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
    let retained = cli.invoke(&base, &secret, Some(import)).await;
    assert!(retained.0 && retained.2.is_empty());
    assert_eq!(
        retained.1,
        original.encode_to_vec(),
        "original import receipt is immutable"
    );
    let mut controller = fixture::reopen(&all).await;
    let revoked_kind = if restart_database {
        "HUMAN_REVIEW"
    } else {
        "IMPORT"
    };
    controller
        .revoke(run.grants[if restart_database { 3 } else { 2 }].grant_id())
        .await
        .unwrap();
    let before_denial = client::inventory(&admin).await;
    let denied = invoke(&cli, &base, &input, &secret).await;
    assert!(!denied.0 && denied.1.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&denied.2).unwrap()["status"],
        403
    );
    assert_eq!(client::inventory(&admin).await, before_denial);
    configuration.assert_redacted(&restarted.stop());
    println!("native_identity_sdk=installed; review=public_admission; corrected_same={corrected_same}; lost_response=committed; retry=exact; receiver_restart=observed; database_restart={restart_database}; revoked={revoked_kind}:403; inputs=synthetic");
}
