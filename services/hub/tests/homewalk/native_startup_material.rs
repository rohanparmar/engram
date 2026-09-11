//! Shared exact pinned file material for real native startup tests.
use super::{fixture, setup};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

pub(super) fn pin(root: &Path, name: &str, bytes: &[u8]) -> Value {
    let path = root.join(name);
    std::fs::write(&path, bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    json!({ "path": path, "sha256": format!("{:x}", Sha256::digest(bytes)) })
}

pub(super) fn installation_files(root: &Path, all: &Value) -> Value {
    let installation = &all["installation"];
    let descriptor_bytes = installation["descriptor_utf8"].as_str().unwrap().as_bytes();
    let descriptor: Value = serde_json::from_slice(descriptor_bytes).unwrap();
    let artifact = |name: &str, bytes: &[u8], reference: &Value| {
        let mut entry = pin(root, name, bytes);
        entry["name"] = reference["name"].clone();
        entry["version"] = reference["version"].clone();
        entry
    };
    json!({
        "descriptor": artifact("installation.json", descriptor_bytes, &installation["descriptor_reference"]),
        "verifier": artifact("verifier.bin", &setup::unhex(installation["verifier_hex"].as_str().unwrap()), &descriptor["verifier_artifact"]),
        "export_policy": artifact("export.bin", &setup::unhex(installation["export_policy_hex"].as_str().unwrap()), &descriptor["export_policy"]),
        "hmac_secret": null,
        "maximum_artifact_bytes": 1_048_576
    })
}

pub(super) fn material_limits() -> Value {
    let limits = fixture::limits();
    json!({
        "max_input_bytes": limits.max_input_bytes,
        "max_document_bytes": limits.max_document_bytes,
        "max_corpus_bytes": limits.max_corpus_bytes,
        "archive": {"max_archive_bytes": limits.archive.max_archive_bytes,
            "max_decoded_bytes": limits.archive.max_decoded_bytes, "max_members": limits.archive.max_members},
        "tree": {"max_document_bytes": limits.tree.max_document_bytes, "max_json_nodes": limits.tree.max_json_nodes,
            "max_json_depth": limits.tree.max_json_depth, "max_leaves": limits.tree.max_leaves,
            "max_tree_nodes": limits.tree.max_tree_nodes, "max_parent_digests": limits.tree.max_parent_digests,
            "max_member_bytes": limits.tree.max_member_bytes, "max_selected_bytes": limits.tree.max_selected_bytes,
            "max_leaf_bytes": limits.tree.max_leaf_bytes}
    })
}

pub(super) fn receiving(
    root: &Path,
    all: &Value,
    raw_manifest: &[u8],
    receiver_database: &str,
) -> Vec<u8> {
    let receiver_pin = pin(root, "receiver.private", receiver_database.as_bytes());
    let document_manifest: Value = serde_json::from_slice(raw_manifest).unwrap();
    let access = document_manifest["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            json!({
                "evidence_id": entry["evidence_id"],
                "root_id": document_manifest["root_id"],
                "relative_path": entry["relative_path"],
                "privacy_class": "SENSITIVE_PERSONAL"
            })
        })
        .collect::<Vec<_>>();
    let native = json!({
        "document_manifest": pin(root, "documents.json", raw_manifest),
        "document_root": root,
        "evidence_access": access,
        "world_profile": pin(root, "world.json", fixture::profile().exact_bytes()),
        "installation": installation_files(root, all),
        "consent_authority": pin(root, "authority.json", all["authority_profile_utf8"].as_str().unwrap().as_bytes()),
        "receiver_connection": receiver_pin,
        "limits": material_limits()
    });
    let receiving = json!({
        "contract_version": "engram.local-homewalk-receiving/v1",
        "human_teaching_assertions": false,
        "native_import": native
    });
    serde_json::to_vec(&receiving).unwrap()
}

pub(super) async fn receiver_only_login(admin: &tokio_postgres::Client) -> String {
    let name = format!("startup_receiver_{}", uuid::Uuid::now_v7().simple());
    let password = uuid::Uuid::now_v7().simple().to_string();
    admin.batch_execute(&format!("CREATE ROLE {name} LOGIN PASSWORD '{password}' NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS; GRANT engram_consent_receiver TO {name}")).await.unwrap();
    let source: tokio_postgres::Config = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL")
        .unwrap()
        .parse()
        .unwrap();
    format!(
        "postgresql://{name}:{password}@127.0.0.1:{}/{}",
        source.get_ports()[0],
        source.get_dbname().unwrap()
    )
}
