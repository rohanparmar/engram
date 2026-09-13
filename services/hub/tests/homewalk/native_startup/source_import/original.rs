//! Untouched producer files composed with separately authored synthetic trust.
//! This does not assert real participant authority, identity or physical accuracy.

use super::{fixture, setup, StartupFiles};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::Duration;
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveLimits};
use engram_core::proto::{ArtifactVersion, HomewalkSourceVerification};
use prost::Message;
use serde_json::{json, Value};

#[path = "../../current_consent_original_fixture.rs"]
#[allow(
    dead_code,
    reason = "shared independently signed consent fixture also exercises standalone owner negatives"
)]
pub(super) mod consent;

pub(super) fn inputs() -> Value {
    let mut all = crate::source_import::app_2271d48_inputs();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../specs/homewalk-demo/v1/fixtures/app-source-2271d48");
    let documents = [
        "capture.homewalk",
        "session-manifest.json",
        "package-index.json",
        "package-seal.json",
        "package-verification.json",
        "hash-tree.json",
        "tree-verification.json",
        "manifest-validation.json",
        "consent-export-receipt.json",
        "privacy-export-receipt.json",
    ]
    .map(|name| std::fs::read(root.join(name)).unwrap());
    let archive = decode_native_archive(
        &documents[0],
        NativeArchiveLimits {
            max_archive_bytes: 67_108_864,
            max_decoded_bytes: 67_108_864,
            max_members: 4096,
        },
    )
    .unwrap();
    let member = archive.member_by_path("evidence/streams/9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363.mcap")
        .unwrap().decoded_bytes();
    assert_eq!(
        consent::sha(member),
        "9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363"
    );
    all["selected_member_base64"] = STANDARD.encode(member).into();
    for (entry, bytes) in all["material"]["documents"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(&documents)
    {
        entry["base64"] = STANDARD.encode(bytes).into();
        entry["exact_sha256"] = consent::sha(bytes).into();
        entry["byte_count"] = bytes.len().into();
    }
    all["material"]["consent_corpus_utf8"] = consent::ORIGINAL.into();
    let profile = all["authority_profile_utf8"]
        .as_str()
        .unwrap()
        .as_bytes()
        .to_vec();
    all["consent"] = consent::fixture_for_profile(&profile, consent::ORIGINAL, Duration::zero());
    let mut descriptor: Value =
        serde_json::from_str(all["installation"]["descriptor_utf8"].as_str().unwrap()).unwrap();
    descriptor["native_tenant_id"] = "tenant:test".into();
    let exact = serde_json::to_string(&descriptor).unwrap();
    all["installation"]["descriptor_reference"]["content_sha256"] =
        consent::sha(exact.as_bytes()).into();
    all["installation"]["descriptor_utf8"] = exact.into();
    // This outer assertion is newly signed in the synthetic local installation;
    // its native originals and the publication's synthetic assertion stay intact.
    let mut assertion = HomewalkSourceVerification::decode(
        std::fs::read(root.join("synthetic-assertion.binpb"))
            .unwrap()
            .as_slice(),
    )
    .unwrap();
    let artifact = |value: &Value| ArtifactVersion {
        name: value["name"].as_str().unwrap().into(),
        version: value["version"].as_str().unwrap().into(),
        content_hash: setup::unhex(value["content_sha256"].as_str().unwrap()),
    };
    assertion.verifier_artifact = Some(artifact(&descriptor["verifier_artifact"]));
    assertion.export_policy = Some(artifact(&descriptor["export_policy"]));
    all["assertion_hex"] = consent::hex(&assertion.encode_to_vec()).into();
    all["provenance"] = "ORIGINAL 2271d48 producer files; SYNTHETIC canonical installation and current controller, no semantic assertions".into();
    all
}

pub(super) async fn configuration(all: &Value, prepared: &mut fixture::Prepared) -> StartupFiles {
    let mut manifest: Value = serde_json::from_slice(&prepared.document_manifest).unwrap();
    manifest["maximum_document_bytes"] = 67_108_864.into();
    prepared.document_manifest = serde_json::to_vec(&manifest).unwrap();
    let mut files = StartupFiles::new(all, prepared).await;
    let mut body = files.receiving();
    body["contract_version"] = "engram.local-homewalk-receiving/v4".into();
    body["aa9_source_verification"] = true.into();
    body["app_source_verification"] = true.into();
    body["app_2271d48_source_verification"] = true.into();
    body["native_import"]["limits"] = json!({
        "max_input_bytes":268_435_456,"max_document_bytes":67_108_864,"max_corpus_bytes":1_048_576,
        "archive":{"max_archive_bytes":67_108_864,"max_decoded_bytes":67_108_864,"max_members":4096},
        "tree":{"max_document_bytes":1_048_576,"max_json_nodes":200_000,"max_json_depth":64,
            "max_leaves":32_768,"max_tree_nodes":65_536,"max_parent_digests":128,
            "max_member_bytes":67_108_864,"max_selected_bytes":67_108_864,"max_leaf_bytes":67_108_864}
    });
    files.set_receiving(&body);
    files
}

fn journal_command(files: &StartupFiles, operation: &str, wire: &[u8], signature: &[u8]) -> Value {
    use super::super::pin;
    let receiving = files.receiving();
    json!({"contract_version":"engram.local-homewalk-consent-command/v3",
        "operation":operation,"database":receiving["native_import"]["receiver_connection"],
        "authority_contract":"engram.current-consent-authority/v4",
        "authority_profile":receiving["native_import"]["consent_authority"],
        "command":pin(&files.root, &uuid::Uuid::now_v7().to_string(), wire),
        "signature":pin(&files.root, &uuid::Uuid::now_v7().to_string(), signature)})
}

async fn invoke(files: &StartupFiles, operation: &str, command: &Value) -> Value {
    let pin = super::super::pin(
        &files.root,
        &uuid::Uuid::now_v7().to_string(),
        &serde_json::to_vec(command).unwrap(),
    );
    let output = super::super::operator::execute(operation, &pin).await;
    files.assert_redacted(&String::from_utf8_lossy(&output.stderr));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

pub(super) async fn withdraw_current(files: &StartupFiles, all: &Value) {
    use super::super::pin;
    let vectors = &all["consent"];
    let profile = all["authority_profile_utf8"].as_str().unwrap().as_bytes();
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let enroll = journal_command(
        files,
        "ENROLL",
        vectors["enrollment_utf8"].as_str().unwrap().as_bytes(),
        &setup::unhex(vectors["enrollment_signature_hex"].as_str().unwrap()),
    );
    // Read the exact receipt using the supported authenticated retry operation.
    let head = invoke(files, "consent-enroll", &enroll).await;
    assert_eq!(head["status"], "COMMITTED");
    assert_eq!(head["journal_revision"], "1");
    let mut corpus: Value = serde_json::from_slice(&consent::bytes(&body["corpus"])).unwrap();
    let withdrawal = consent::withdrawal(&corpus["consents"][1], vectors);
    corpus["revocations"]
        .as_array_mut()
        .unwrap()
        .push(withdrawal);
    let update = json!({"contract_version":"engram.current-consent-append/v1",
        "enrollment_id":body["enrollment_id"],"request_id":"configured-original-withdrawal",
        "expected_revision":1,"expected_head_sha256":head["journal_head_sha256"],
        "signer_actor_id":body["participant_authorities"][0]["key"]["actor_id"],
        "corpus":consent::source(0x4b, &serde_json::to_vec(&corpus).unwrap())});
    let native = &files.receiving()["native_import"];
    let source_configuration = json!({"contract_version":"engram.local-homewalk-source-policy/v1",
        "database":pin(&files.root,"withdrawal-app.private",files.app_database.as_bytes()),
        "source_profile":files.profile_pin,"source_policy":files.policy_pin});
    let event = setup::signed_source(
        &serde_json::from_slice(profile).unwrap(),
        vectors,
        &update["corpus"],
        "participant",
        update["signer_actor_id"].as_str().unwrap(),
    );
    let source_command = json!({"contract_version":"engram.local-homewalk-consent-source/v3",
        "source_configuration":pin(&files.root,"withdrawal-source.json",&serde_json::to_vec(&source_configuration).unwrap()),
        "authority_contract":"engram.current-consent-authority/v4","authority_profile":native["consent_authority"],
        "event":pin(&files.root,"withdrawal-event.binpb",&event)});
    let admitted = invoke(files, "consent-admit-source", &source_command).await;
    assert_eq!(admitted["status"], "ACCEPTED");
    let (wire, signature) = consent::signed(profile, vectors, &update, "participant");
    let append = journal_command(files, "APPEND", &wire, &signature);
    let receipt = invoke(files, "consent-append", &append).await;
    assert_eq!(receipt["status"], "COMMITTED");
    assert_eq!(receipt["journal_revision"], "2");
    assert_eq!(invoke(files, "consent-append", &append).await, receipt);
    assert_eq!(invoke(files, "consent-enroll", &enroll).await, head);
}
