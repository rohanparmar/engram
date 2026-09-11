//! Fresh public owners over retained files and persisted state, not process restart.

use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::Duration;

use engram_core::proto::{
    HomewalkImportReceipt, HomewalkSourceVerification, HomewalkVerifiedImportRequest,
};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::super::super::super::setup;
use super::super::super::{self as mapping, fixture as original};

#[path = "cold_owner/denials.rs"]
mod denials;
#[path = "cold_owner/expiry.rs"]
mod expiry;
#[path = "cold_owner/reconstruct.rs"]
mod reconstruct;

struct Retained {
    directory: original::Directory,
    expected_receipt: Vec<u8>,
    inventory: Vec<(&'static str, usize, [u8; 32])>,
}

fn private_file(root: &Path, name: &str, raw: &[u8]) {
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(root.join(name))
        .unwrap()
        .write_all(raw)
        .unwrap();
}

async fn retain(run: mapping::Run, all: &Value, expected_receipt: Vec<u8>) -> Retained {
    let mapping::Run {
        store,
        owner,
        grants,
        request,
        control,
        directory,
        document_manifest: _,
    } = run;
    private_file(
        &directory.0,
        "receiving-fixture.json",
        &serde_json::to_vec(all).unwrap(),
    );
    private_file(&directory.0, "exact-command.pb", &request.encode_to_vec());
    private_file(
        &directory.0,
        "import-header.private",
        grants[2].secret().expose_header().as_bytes(),
    );
    private_file(
        &directory.0,
        "world-profile.json",
        include_bytes!("../../../../../../../config/demo/world-memory-profile.json"),
    );
    let assertion = HomewalkSourceVerification::decode(
        setup::unhex(all["assertion_hex"].as_str().unwrap()).as_slice(),
    )
    .unwrap();
    let p: Value = serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let selections = assertion
        .documents
        .iter()
        .map(|d| d.source.as_ref().unwrap())
        .chain(assertion.members.iter().map(|m| m.source.as_ref().unwrap()));
    let entries: Vec<_> = selections
        .enumerate()
        .map(|(index, source)| {
            json!({
                "evidence_id": uuid::Uuid::from_slice(&source.event_id).unwrap(),
                "relative_path": format!("document-{index}.bin")
            })
        })
        .collect();
    private_file(
        &directory.0,
        "documents.json",
        &serde_json::to_vec(&json!({
            "profile":"engram.local-native-documents/v1", "root_id":"native-import-fixture",
            "tenant_id":p["tenant_id"], "site_id":p["site_id"], "actor_id":p["operator_actor_id"],
            "purpose":"fixture", "maximum_document_bytes":1_048_576, "entries":entries
        }))
        .unwrap(),
    );
    drop((store, owner, grants, request, control));
    let inventory = inventory().await;
    Retained {
        directory,
        expected_receipt,
        inventory,
    }
}

async fn inventory() -> Vec<(&'static str, usize, [u8; 32])> {
    let observer = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let mut result = Vec::new();
    for table in [
        "claims",
        "claim_edges",
        "entities",
        "homewalk_external_identities",
        "homewalk_identity_reviews",
        "homewalk_identity_evidence",
        "identity_hypotheses",
        "identity_resolution_outcomes",
        "evidence_segments",
        "event_evidence_segments",
        "events",
        "event_admission_records",
        "homewalk_model_bindings",
        "homewalk_consent_enrollments",
        "homewalk_capability_grants",
        "homewalk_source_admissions",
        "mcap_catalogs",
        "mcap_schemas",
        "mcap_channels",
        "mcap_messages",
        "mcap_metadata_records",
        "event_mcap_evidence_references",
    ] {
        let rows = observer
            .query(
                &format!(
                    "SELECT to_jsonb(r)::text FROM engram.{table} r ORDER BY to_jsonb(r)::text"
                ),
                &[],
            )
            .await
            .unwrap();
        let mut hash = Sha256::new();
        for row in &rows {
            let value: String = row.get(0);
            hash.update(u64::try_from(value.len()).unwrap().to_be_bytes());
            hash.update(value.as_bytes());
        }
        result.push((table, rows.len(), hash.finalize().into()));
    }
    result
}

async fn assert_persisted(retained: &Retained) {
    let all: Value = serde_json::from_slice(
        &std::fs::read(retained.directory.0.join("receiving-fixture.json")).unwrap(),
    )
    .unwrap();
    let request = HomewalkVerifiedImportRequest::decode(
        std::fs::read(retained.directory.0.join("exact-command.pb"))
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let receipt = HomewalkImportReceipt::decode(retained.expected_receipt.as_slice()).unwrap();
    assert_eq!(receipt.claim_ids.len(), 1);
    assert_eq!(receipt.entity_mappings.len(), 1);
    super::assert_claim(&all, &request, &receipt).await;
    mapping::assert_canonical_identity(&request, &receipt).await;
    assert_eq!(super::effect_counts().await, [1, 2, 0, 0, 0]);
    assert_eq!(mapping::canonical_counts().await, [1, 1, 1, 1, 2, 1]);
    assert_eq!(
        inventory().await,
        retained.inventory,
        "no changed or duplicate canonical/source effects"
    );
    let segments: Vec<_> = retained
        .inventory
        .iter()
        .filter(|(table, _, _)| matches!(*table, "evidence_segments" | "event_evidence_segments"))
        .map(|(_, count, _)| *count)
        .collect();
    assert_eq!(
        segments,
        [2, 2],
        "one Segment per exact selector and no orphans"
    );
}

async fn no_receiving_connections() {
    let observer = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let row = observer.query_one("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND backend_type='client backend' AND pid<>pg_backend_pid()", &[]).await.unwrap();
            if row.get::<_, i64>(0) == 0 { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("all old receiving connections must close before reconstruction");
    drop(observer);
}

async fn prepare() -> Retained {
    let all = super::fixture();
    Box::pin(prepare_with(all)).await
}

async fn prepare_with(all: Value) -> Retained {
    let run = mapping::prepare_with(all.clone()).await;
    super::create_place(&all).await;
    Box::pin(retain_success(run, &all)).await
}

async fn retain_success(mut run: mapping::Run, all: &Value) -> Retained {
    let expected = mapping::reconcile(&mut run).await.unwrap();
    super::assert_claim(
        all,
        &run.request,
        &HomewalkImportReceipt::decode(expected.as_slice()).unwrap(),
    )
    .await;
    let retained = retain(run, all, expected).await;
    no_receiving_connections().await;
    retained
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_claim_cold_owners_recover_exact_receipt_and_two_derivations() {
    let retained = prepare().await;
    let mut receiving = reconstruct::open(&retained.directory.0).await;
    assert!(
        receiving.retry(&retained.directory.0).await.unwrap() == retained.expected_receipt,
        "exact original receipt bytes"
    );
    assert_persisted(&retained).await;
    drop(receiving);
    no_receiving_connections().await;
    let mut second = reconstruct::open(&retained.directory.0).await;
    assert!(
        second.retry(&retained.directory.0).await.unwrap() == retained.expected_receipt,
        "second cold retry is byte-identical"
    );
    assert_persisted(&retained).await;
}
