//! Original personal export, synthetic local actors, public operator/Hub/SDK only.
//! No participant enrollment, consent source or consent receiver is constructed.

use super::{consumer, fixture, post, setup, teaching, Process};
use crate::native_startup::{client, material, operator, StartupFiles};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_core::event::evidence_object_schema_registration;
use engram_core::homewalk_admission::{
    personal_b830c82_source_verification_schema_registrations,
    personal_bounded_source_verification_schema_registrations,
    personal_source_verification_schema_registrations,
};
use engram_core::homewalk_image_teaching::image_teaching_schema_registrations;
use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::proto::{
    ArtifactVersion, EvidenceKind, EvidenceObject, EvidenceReference, HomewalkSourceImportReceipt,
    HomewalkSourceImportRequest, HomewalkSourceVerification, PrivacyClass, RetentionClass,
};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[path = "../../../../../../../tests/homewalk_demo/personal_original.rs"]
mod original;

#[path = "../../../../../../../tests/homewalk_demo/personal_b830_original.rs"]
mod b830_original;

#[path = "../../../../../../../tests/homewalk_demo/personal_bounded_original.rs"]
mod bounded_original;

#[path = "personal/b830c82.rs"]
mod b830c82;

#[path = "personal/bounded.rs"]
mod bounded;

#[path = "personal/correction.rs"]
mod correction;

#[path = "personal/signing.rs"]
mod signing;

#[path = "personal/identity.rs"]
mod identity;

const IMPORT: &str = "engram.homewalk-source-import/v2";
const TEACHING: &str = "engram.homewalk-human-image-teaching/v2";

#[derive(Clone, Copy, PartialEq)]
enum FixtureProfile {
    Original3def75f,
    B830c82,
    Bounded22ba9d8,
}

impl FixtureProfile {
    fn load_original(self) -> (original::Original, NativeMaterialLimits) {
        match self {
            Self::Original3def75f => (original::Original::load(), original::limits()),
            Self::B830c82 => {
                let input = b830_original::Original::load();
                (
                    original::Original {
                        assertion: input.assertion,
                        documents: input.documents,
                        mcap: input.mcap,
                    },
                    b830_original::limits(),
                )
            }
            Self::Bounded22ba9d8 => {
                let input = bounded_original::Original::load();
                (
                    original::Original {
                        assertion: input.assertion,
                        documents: input.documents,
                        mcap: input.mcap,
                    },
                    bounded_original::limits(),
                )
            }
        }
    }

    fn registration(self) -> engram_core::event::EventSchemaRegistration<'static> {
        match self {
            Self::Original3def75f => personal_source_verification_schema_registrations()[0],
            Self::B830c82 => personal_b830c82_source_verification_schema_registrations()[0],
            Self::Bounded22ba9d8 => personal_bounded_source_verification_schema_registrations()[0],
        }
    }

    fn route(self) -> &'static str {
        match self {
            Self::Original3def75f => "/v1/homewalk/source-verifications/personal-3def75f",
            Self::B830c82 => "/v1/homewalk/source-verifications/personal-b830c82",
            Self::Bounded22ba9d8 => "/v1/homewalk/source-verifications/personal-bounded-22ba9d8",
        }
    }

    fn receiving_limits(self, native_limits: NativeMaterialLimits) -> Value {
        let mut limits = material::material_limits();
        limits["max_input_bytes"] = (32 * 1_048_576).into();
        limits["max_corpus_bytes"] = 0.into();
        limits["archive"] = json!({"max_archive_bytes":native_limits.archive.max_archive_bytes,
            "max_decoded_bytes":native_limits.archive.max_decoded_bytes,"max_members":native_limits.archive.max_members});
        limits["tree"] = json!({"max_document_bytes":1_048_576,"max_json_nodes":100_000,"max_json_depth":64,
            "max_leaves":4096,"max_tree_nodes":8192,"max_parent_digests":1024,"max_member_bytes":8*1_048_576,
            "max_selected_bytes":16*1_048_576,"max_leaf_bytes":8*1_048_576});
        if self == Self::Bounded22ba9d8 {
            limits["max_input_bytes"] = native_limits.max_input_bytes.into();
            limits["max_document_bytes"] = native_limits.max_document_bytes.into();
            let tree = native_limits.tree;
            limits["tree"] = json!({"max_document_bytes":tree.max_document_bytes,
                "max_json_nodes":tree.max_json_nodes,"max_json_depth":tree.max_json_depth,
                "max_leaves":tree.max_leaves,"max_tree_nodes":tree.max_tree_nodes,
                "max_parent_digests":tree.max_parent_digests,"max_member_bytes":tree.max_member_bytes,
                "max_selected_bytes":tree.max_selected_bytes,"max_leaf_bytes":tree.max_leaf_bytes});
        }
        limits
    }
}

struct PersonalFixture {
    fixture_profile: FixtureProfile,
    directory: fixture::Directory,
    files: StartupFiles,
    all: Value,
    assertion: HomewalkSourceVerification,
    source_events: Vec<Vec<u8>>,
    catalog: PathBuf,
    source_configuration: Value,
    capabilities: BTreeMap<&'static str, String>,
    grants: BTreeMap<&'static str, Value>,
}

fn sha(wire: &[u8]) -> String {
    format!("{:x}", Sha256::digest(wire))
}

async fn invoke(root: &Path, operation: &str, body: &Value) -> Value {
    let pinned = material::pin(
        root,
        &format!("{}.json", Uuid::now_v7()),
        &serde_json::to_vec(body).unwrap(),
    );
    let output = operator::execute(operation, &pinned).await;
    assert!(
        output.status.success(),
        "operator {operation}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

impl PersonalFixture {
    async fn new() -> Self {
        Self::with_correction_permission(false).await
    }

    async fn with_correction_permission(correction: bool) -> Self {
        Self::with_profile(FixtureProfile::Original3def75f, correction).await
    }

    async fn with_profile(fixture_profile: FixtureProfile, correction: bool) -> Self {
        Self::with_permissions(fixture_profile, correction, false).await
    }

    #[allow(
        clippy::too_many_lines,
        reason = "explicit profile and HUMAN permissions are provisioned together in one owned fixture"
    )]
    async fn with_permissions(
        fixture_profile: FixtureProfile,
        correction: bool,
        identity: bool,
    ) -> Self {
        let (original, native_limits) = fixture_profile.load_original();
        let baseline = fixture::fixture();
        let all = json!({"source_profile_utf8":baseline["source_profile_utf8"],
            "source_actors":baseline["source_actors"], "selected_member_base64":STANDARD.encode(&original.mcap)});
        let profile: Value =
            serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
        let path = std::env::temp_dir().join(format!("engram-personal-runtime-{}", Uuid::now_v7()));
        std::fs::create_dir(&path).unwrap();
        let directory = fixture::Directory(path);
        let root = &directory.0;
        let profile_pin = material::pin(
            root,
            "profile.json",
            all["source_profile_utf8"].as_str().unwrap().as_bytes(),
        );
        let app_database = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
        let database = material::pin(root, "app.private", app_database.as_bytes());
        provision_scope(root, &profile_pin, &profile, &all).await;
        let mut policy = source_policy(&all, &profile);
        if correction {
            policy["sources"][2]["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push(
                    engram_core::homewalk_image_correction::image_correction_schema_registrations()
                        [0]
                    .event_type
                    .into(),
                );
        }
        if identity {
            policy["sources"][2]["allowed_event_types"]
                .as_array_mut()
                .unwrap()
                .push(
                    engram_core::homewalk_image_identity::image_identity_schema_registrations()[0]
                        .event_type
                        .into(),
                );
        }
        policy["sources"][2]["allowed_event_types"]
            .as_array_mut()
            .unwrap()
            .sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        let policy_pin = material::pin(
            root,
            "source-policy.json",
            &serde_json::to_vec(&policy).unwrap(),
        );
        let source_configuration = material::pin(
            root,
            "source-configuration.json",
            &serde_json::to_vec(&json!({
            "contract_version":"engram.local-homewalk-source-policy/v1", "database":database,
            "source_profile":profile_pin,"source_policy":policy_pin}))
            .unwrap(),
        );
        let installed = operator::execute("install-source-policy", &source_configuration).await;
        assert!(
            installed.status.success(),
            "{}",
            String::from_utf8_lossy(&installed.stderr)
        );
        let (capabilities, grants) =
            provision_capabilities(root, &source_configuration, &all).await;
        let (installation, assertion) = installation(root, &baseline, &original, fixture_profile);
        let (documents, access, catalog, source_events) =
            source_files(root, &all, &profile, &original, &assertion, fixture_profile);
        let limits = fixture_profile.receiving_limits(native_limits);
        let mut receiving = json!({"contract_version":"engram.local-homewalk-receiving/v6",
            "human_teaching_assertions":false,"personal_source_verification":true,
            "image_teaching":{"entity_privacy_scope":["captured-human-teaching"]},
            "native_import":{"document_manifest":documents,"document_root":root,"evidence_access":access,
                "world_profile":material::pin(root,"world.json",fixture::profile().exact_bytes()),
                "installation":installation,"limits":limits}});
        if fixture_profile != FixtureProfile::Original3def75f {
            receiving["contract_version"] = match fixture_profile {
                FixtureProfile::B830c82 => "engram.local-homewalk-receiving/v8",
                FixtureProfile::Bounded22ba9d8 => "engram.local-homewalk-receiving/v9",
                FixtureProfile::Original3def75f => unreachable!(),
            }
            .into();
            receiving["image_history_contract"] =
                "engram.homewalk-image-teaching-history/v1".into();
        }
        if identity {
            assert!(fixture_profile == FixtureProfile::Bounded22ba9d8);
            receiving["contract_version"] = "engram.local-homewalk-receiving/v10".into();
            receiving["image_identity_contract"] = "engram.homewalk-human-image-identity/v1".into();
        }
        let files = StartupFiles {
            app_database,
            profile,
            profile_pin,
            policy_pin,
            receiving_pin: material::pin(
                root,
                "receiving.json",
                &serde_json::to_vec(&receiving).unwrap(),
            ),
            receiver_database: String::new(),
            root: root.clone(),
        };
        Self {
            fixture_profile,
            directory,
            files,
            all,
            assertion,
            source_events,
            catalog,
            source_configuration,
            capabilities,
            grants,
        }
    }

    fn start(&self) -> Process {
        Process::start(self.command())
    }

    fn command(&self) -> std::process::Command {
        let mut command = self.files.command();
        command
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_MANIFEST", &self.catalog)
            .env("ENGRAM_HUB_LOCAL_EVIDENCE_ROOT", &self.directory.0)
            .env(
                "ENGRAM_HUB_LOCAL_EVIDENCE_CAPABILITY",
                "personal-test-catalog-explicit-synthetic",
            );
        command
    }

    async fn admit(&self, cli: &client::Cli, process: &Process) -> HomewalkSourceImportRequest {
        for event in &self.source_events {
            let result = post(
                process.address,
                "/v1/homewalk/sources",
                "engram.homewalk-source-admission/v1",
                &self.capabilities["capture"],
                event.clone(),
                None,
            )
            .await;
            assert_eq!(
                result.0,
                axum::http::StatusCode::OK,
                "capture admission: {}",
                result.0
            );
        }
        let identity = Uuid::now_v7();
        let wire = signing::sign(self, cli, identity).await;
        let result = post(
            process.address,
            self.fixture_profile.route(),
            "engram.homewalk-personal-source-admission/v1",
            &self.capabilities["import"],
            wire,
            None,
        )
        .await;
        assert_eq!(
            result.0,
            axum::http::StatusCode::OK,
            "source assertion: {}",
            result.0
        );
        let mut all = self.all.clone();
        all["assertion_hex"] = crate::source_import::hex(&self.assertion.encode_to_vec()).into();
        let mut command = crate::source_import::request(&all, identity.as_bytes().to_vec());
        command.contract_version = IMPORT.into();
        command
    }

    fn teaching(
        &self,
        command: &HomewalkSourceImportRequest,
        receipt: &HomewalkSourceImportReceipt,
    ) -> engram_core::proto::HomewalkHumanImageTeaching {
        if self.fixture_profile == FixtureProfile::Bounded22ba9d8 {
            super::teaching_with_source_limits(
                &self.all,
                command,
                receipt,
                &bounded_image_source_limits(),
            )
        } else {
            teaching(&self.all, command, receipt)
        }
    }

    async fn memory(
        &self,
        cli: &client::Cli,
        process: &Process,
        operation: &str,
        arguments: &[&str],
    ) -> (bool, Vec<u8>, Vec<u8>) {
        let mut command =
            std::process::Command::new(cli.installation.0.join("venv/bin/engram-memory"));
        command
            .env_clear()
            .current_dir(&cli.installation.0)
            .args([
                operation,
                "--api",
                &format!("http://{}", process.address),
                "--scope",
            ])
            .arg(&cli.scope)
            .args(arguments);
        let secrets = [
            self.capabilities["memory"].clone(),
            self.capabilities["evidence"].clone(),
        ];
        let mut credentials = json!({"memory_capability":secrets[0]});
        if operation == "personal-evidence" || operation == "personal-history-evidence" {
            credentials["evidence_capability"] = secrets[1].clone().into();
            if self.fixture_profile == FixtureProfile::Bounded22ba9d8 {
                command.args(["--evidence-contract", "personal-bounded"]);
            }
        }
        let input = serde_json::to_vec(&credentials).unwrap();
        tokio::task::spawn_blocking(move || {
            client::run_private_command(command, &input, &[&secrets[0], &secrets[1]])
        })
        .await
        .unwrap()
    }

    async fn revoke(&self, capability: &str) {
        let body = json!({"contract_version":"engram.local-homewalk-capability-revoke/v1",
            "source_configuration":self.source_configuration,"grant_id":self.grants[capability]["grant_id"]});
        assert_eq!(
            invoke(&self.directory.0, "revoke-capability", &body).await["status"],
            "CAPABILITY_REVOKED"
        );
    }

    fn assert_read_window(&self, remaining: std::time::Duration) {
        let deadline = chrono::Utc::now() + chrono::Duration::from_std(remaining).unwrap();
        for capability in ["memory", "evidence"] {
            let expires = chrono::DateTime::parse_from_rfc3339(
                self.grants[capability]["expires_at"].as_str().unwrap(),
            )
            .unwrap();
            assert!(expires > deadline, "read grant must remain unexpired");
        }
    }
}

async fn provision_scope(root: &Path, profile_pin: &Value, profile: &Value, all: &Value) {
    let mut actors = vec![
        json!({"actor_id":profile["operator_actor_id"],"actor_type":"SERVICE",
        "display_name":"Synthetic local controller","purposes":["fixture"]}),
    ];
    for (name, kind) in [
        ("capture", "ADAPTER"),
        ("bridge", "SERVICE"),
        ("human", "HUMAN"),
    ] {
        actors.push(
            json!({"actor_id":all["source_actors"][name],"actor_type":kind,
            "display_name":format!("Synthetic {name}"),"purposes":["fixture"]}),
        );
    }
    let body = json!({"contract_version":"engram.local-homewalk-scope/v1",
        "database":material::pin(root,"admin.private",std::env::var("ENGRAM_CURRENT_CONSENT_ADMIN_URL").unwrap().as_bytes()),
        "source_profile":profile_pin,"tenant_display_name":"Golden fixture tenant","site_display_name":"Golden fixture site",
        "site_purposes":["fixture"],"actors":actors});
    assert_eq!(
        invoke(root, "initialize-scope", &body).await["status"],
        "SCOPE_REGISTERED"
    );
}

fn source_policy(all: &Value, profile: &Value) -> Value {
    let mut policy: Value = serde_json::from_slice(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/event-source-admission/draft-m1-002-source-profile.json"
    )))
    .unwrap();
    policy["effective_at"] = json!({"seconds":1_700_000_000,"nanos":0});
    policy["sources"] = [
        ("capture",evidence_object_schema_registration().event_type),
        ("bridge",personal_source_verification_schema_registrations()[0].event_type),
        ("human",image_teaching_schema_registrations()[0].event_type),
    ].into_iter().map(|(name,event)| {
        let actor = fixture::id(&all["source_actors"][name]);
        json!({"tenant_id":fixture::id(&profile["tenant_id"]).simple().to_string(),
            "site_id":fixture::id(&profile["site_id"]).simple().to_string(),"source_actor_id":actor.simple().to_string(),
            "allowed_event_types":[event],"keys":[{"public_key":crate::source_import::hex(fixture::key(actor).verifying_key().as_bytes()),
                "not_before":{"seconds":1_700_000_000,"nanos":0},"not_after":{"seconds":1_900_000_000,"nanos":0},"lifecycle":"ACTIVE"}]})
    }).collect::<Vec<_>>().into();
    policy
}

async fn provision_capabilities(
    root: &Path,
    source: &Value,
    all: &Value,
) -> (
    BTreeMap<&'static str, String>,
    BTreeMap<&'static str, Value>,
) {
    let mut result = BTreeMap::new();
    let mut grants = BTreeMap::new();
    for (name, actor, role, kind) in [
        ("capture", "capture", "CAPTURE", "IMPORT"),
        ("import", "bridge", "BRIDGE", "IMPORT"),
        ("review", "human", "HUMAN", "REVIEW"),
        ("memory", "bridge", "BRIDGE", "MEMORY_READ"),
        ("evidence", "bridge", "BRIDGE", "EVIDENCE_READ"),
    ] {
        let file = root.join(format!("{name}.private"));
        let body = json!({"contract_version":"engram.local-homewalk-capability-issue/v1","source_configuration":source,
            "actor_id":all["source_actors"][actor],"source_role":role,"capability_kind":kind,"ttl_ms":600_000,"capability_file":file});
        let receipt = invoke(root, "issue-capability", &body).await;
        assert_eq!(receipt["status"], "CAPABILITY_ISSUED");
        grants.insert(name, receipt);
        result.insert(name, std::fs::read_to_string(file).unwrap());
    }
    (result, grants)
}

fn installation(
    root: &Path,
    baseline: &Value,
    original: &original::Original,
    fixture_profile: FixtureProfile,
) -> (Value, HomewalkSourceVerification) {
    let mut descriptor: Value = serde_json::from_str(
        baseline["installation"]["descriptor_utf8"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let native: Value = serde_json::from_slice(&original.documents[8]).unwrap();
    let (version, revision, profile) = match fixture_profile {
        FixtureProfile::Original3def75f => (
            "engram.homewalk-native-installation/v5",
            "3def75fba38da3eb7006c2d34ff1dc32da73018e",
            "homewalk-3def75f-personal-verification/v1",
        ),
        FixtureProfile::B830c82 => (
            "engram.homewalk-native-installation/v6",
            "b830c82f0c329e7ca0c84efc737ae5a42aad641d",
            "homewalk-b830c82-personal-verification/v1",
        ),
        FixtureProfile::Bounded22ba9d8 => (
            "engram.homewalk-native-installation/v7",
            "22ba9d8782713267f78d9e222faa77fe8a51889e",
            "homewalk-22ba9d8-personal-bounded-verification/v1",
        ),
    };
    descriptor["contract_version"] = version.into();
    descriptor["homewalk_revision"] = revision.into();
    descriptor["native_profile"] = profile.into();
    descriptor["native_tenant_id"] = native["tenantID"].clone();
    descriptor["native_site_id"] = native["siteID"].clone();
    let profile: Value =
        serde_json::from_str(baseline["source_profile_utf8"].as_str().unwrap()).unwrap();
    let mut policy = json!({"contract_version":"engram.homewalk-personal-device-policy/v1",
        "name":"synthetic-personal-policy","version":"1",
        "approval_proposal_sha256":"8f9df0182ce68b25167fa00bff0097f1c20a48121165b6c13875c9d3fe91114d",
        "capture_scope":"LOCAL_IPHONE_PERSONAL_OBJECT_PLACE","participant_consent":"NOT_REQUIRED",
        "privacy_label":"RESTRICTED","retention":"UNTIL_MANUAL_DELETION","transfer":"MANUAL_EXPORT_ONLY",
        "teaching":"HUMAN_CONFIRMATION_REQUIRED","controller_actor_id":profile["operator_actor_id"],
        "native_operator_id":native["operatorID"]});
    for field in [
        "engram_tenant_id",
        "engram_site_id",
        "engram_purpose",
        "producer_namespace",
        "source_profile_sha256",
        "native_tenant_id",
        "native_site_id",
    ] {
        policy[field] = descriptor[field].clone();
    }
    let artifact = |name: &str, wire: &[u8], reference: &Value| {
        let mut pinned = material::pin(root, name, wire);
        pinned["name"] = reference["name"].clone();
        pinned["version"] = reference["version"].clone();
        pinned
    };
    let policy_wire = serde_json::to_vec(&policy).unwrap();
    descriptor["personal_policy"] = json!({"name":policy["name"],"version":policy["version"],"content_sha256":sha(&policy_wire)});
    let descriptor_wire = serde_json::to_vec(&descriptor).unwrap();
    let verifier = setup::unhex(baseline["installation"]["verifier_hex"].as_str().unwrap());
    let export = setup::unhex(
        baseline["installation"]["export_policy_hex"]
            .as_str()
            .unwrap(),
    );
    let config = json!({"descriptor":artifact("installation.json",&descriptor_wire,&descriptor),
        "verifier":artifact("verifier.bin",&verifier,&descriptor["verifier_artifact"]),
        "export_policy":artifact("export.bin",&export,&descriptor["export_policy"]),
        "personal_policy":artifact("personal-policy.json",&policy_wire,&policy),"maximum_artifact_bytes":1_048_576});
    let mut assertion = HomewalkSourceVerification::decode(original.assertion.as_slice()).unwrap();
    let reference = |v: &Value| ArtifactVersion {
        name: v["name"].as_str().unwrap().into(),
        version: v["version"].as_str().unwrap().into(),
        content_hash: setup::unhex(v["content_sha256"].as_str().unwrap()),
    };
    assertion.verifier_artifact = Some(reference(&descriptor["verifier_artifact"]));
    assertion.export_policy = Some(reference(&descriptor["export_policy"]));
    (config, assertion)
}

fn selected_rgb_ordinal(mcap: &[u8]) -> u64 {
    let index =
        engram_mcap_adapter::index_bytes(mcap, None, &bounded_image_source_limits()).unwrap();
    let mut selected = index
        .messages
        .iter()
        .filter(|message| message.sequence == 2);
    let frame = selected.next().unwrap().channel_message_ordinal;
    assert!(selected.next().is_none());
    frame
}

fn source_files(
    root: &Path,
    all: &Value,
    profile: &Value,
    original: &original::Original,
    assertion: &HomewalkSourceVerification,
    fixture_profile: FixtureProfile,
) -> (Value, Vec<Value>, PathBuf, Vec<Vec<u8>>) {
    let root_id = "native-import-fixture";
    let mut entries = Vec::new();
    let mut access = Vec::new();
    let mut events = Vec::new();
    let bounded = fixture_profile == FixtureProfile::Bounded22ba9d8;
    let selected_frame = bounded.then(|| selected_rgb_ordinal(&original.mcap));
    let mut sources = assertion
        .documents
        .iter()
        .zip(&original.documents)
        .map(|(d, bytes)| (d.source.as_ref().unwrap(), bytes, false))
        .collect::<Vec<_>>();
    sources.push((
        assertion.members[0].source.as_ref().unwrap(),
        &original.mcap,
        true,
    ));
    for (index, (selection, bytes, mcap)) in sources.into_iter().enumerate() {
        let id = Uuid::from_slice(&selection.event_id).unwrap();
        let relative = format!("document-{index}.bin");
        std::fs::write(root.join(&relative), bytes).unwrap();
        entries.push(json!({"evidence_id":id,"relative_path":relative}));
        access.push(json!({"evidence_id":id,"root_id":root_id,"relative_path":relative,"privacy_class":"SENSITIVE_PERSONAL"}));
        let object = EvidenceObject {
            evidence_id: id.as_bytes().to_vec(),
            site_id: fixture::id(&profile["site_id"]).as_bytes().to_vec(),
            source_actor_id: fixture::id(&all["source_actors"]["capture"])
                .as_bytes()
                .to_vec(),
            kind: if mcap {
                EvidenceKind::Mcap
            } else {
                EvidenceKind::Document
            } as i32,
            uri: format!("fixture-native:{id}"),
            mime_type: if mcap {
                "application/x-mcap"
            } else {
                "application/octet-stream"
            }
            .into(),
            byte_size: bytes.len() as u64,
            sha256: Sha256::digest(bytes).to_vec(),
            created_at: Some(prost_types::Timestamp {
                seconds: 1_767_225_600,
                nanos: 0,
            }),
            privacy_class: PrivacyClass::SensitivePersonal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        events.push(fixture::signed(
            all,
            fixture::id(&all["source_actors"]["capture"]),
            &selection.event_id,
            evidence_object_schema_registration(),
            object.encode_to_vec(),
            vec![EvidenceReference {
                evidence_id: id.as_bytes().to_vec(),
                frame_start: if mcap { selected_frame } else { None },
                frame_end: if mcap {
                    selected_frame.map(|frame| frame + 1)
                } else {
                    None
                },
                channel_or_topic: if mcap {
                    "/homewalk/v2/rgb".into()
                } else {
                    String::new()
                },
                ..Default::default()
            }],
        ));
    }
    let (document_profile, maximum_document_bytes) = if bounded {
        ("engram.local-native-documents/v2", 1_073_741_824_u64)
    } else {
        ("engram.local-native-documents/v1", 8 * 1_048_576)
    };
    let documents = json!({"profile":document_profile,"root_id":root_id,
        "tenant_id":profile["tenant_id"],"site_id":profile["site_id"],"actor_id":profile["operator_actor_id"],
        "purpose":profile["purpose"],"maximum_document_bytes":maximum_document_bytes,"entries":entries});
    let catalog = json!({"profile":"engram.local-evidence-catalog/v0","rootId":root_id,"tenantId":profile["tenant_id"],
        "siteId":profile["site_id"],"principalId":profile["operator_actor_id"],"purpose":profile["purpose"],
        "entries":[{"evidenceId":Uuid::from_slice(&assertion.members[0].source.as_ref().unwrap().event_id).unwrap(),
            "relativePath":"document-11.bin","contentSha256":sha(&original.mcap),"privacyClass":"SENSITIVE_PERSONAL"}]});
    (
        material::pin(
            root,
            "documents.json",
            &serde_json::to_vec(&documents).unwrap(),
        ),
        access,
        PathBuf::from(
            material::pin(root, "catalog.json", &serde_json::to_vec(&catalog).unwrap())["path"]
                .as_str()
                .unwrap(),
        ),
        events,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit private original personal export, public operator and configured receiver against disposable PostgreSQL"]
async fn personal_original_source_and_human_teaching_need_no_participant_journal() {
    exercise(false, FixtureProfile::Original3def75f).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "pinned bounded producer originals, installed public SDK and owned PostgreSQL"]
async fn personal_bounded_original_teaching_reopens_after_receiver_restart() {
    exercise(false, FixtureProfile::Bounded22ba9d8).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit private original personal export and dedicated owned PostgreSQL restart"]
async fn personal_original_teaching_survives_database_process_restart() {
    exercise(true, FixtureProfile::Original3def75f).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "ordered public import, HUMAN teaching, cold SDK reads and current capability revocation"
)]
async fn exercise(restart_database: bool, fixture_profile: FixtureProfile) {
    let consumer_control = std::env::var_os("ENGRAM_MEMORY_CONSUMER_CONTROL");
    assert!(consumer_control.is_none() || !restart_database);
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let fixture = PersonalFixture::with_profile(fixture_profile, false).await;
    // Catalog startup indexes already admitted EvidenceObjects. Bootstrap those
    // signed records over the same public receiver before opening the catalog.
    let mut process = Process::start(fixture.files.command());
    let command = fixture.admit(&cli, &process).await;
    std::fs::write(&cli.command, command.encode_to_vec()).unwrap();
    let context = fixture::context(&fixture.all);
    let scope = engram_core::proto::Scope {
        tenant_id: context.tenant_id().as_bytes().to_vec(),
        site_id: context.site_id().as_bytes().to_vec(),
        purpose: context.purpose().into(),
        privacy_class: context.privacy_class() as i32,
        ..Default::default()
    };
    std::fs::write(&cli.scope, scope.encode_to_vec()).unwrap();
    fixture.files.assert_redacted(&process.stop());
    let mut process = fixture.start();
    let imported = post(
        process.address,
        "/v2/homewalk/source-imports",
        IMPORT,
        &fixture.capabilities["import"],
        command.encode_to_vec(),
        Some("personal-source-key"),
    )
    .await;
    assert_eq!(
        imported.0,
        axum::http::StatusCode::OK,
        "import status {}",
        imported.0
    );
    let receipt = HomewalkSourceImportReceipt::decode(imported.1.as_slice()).unwrap();
    assert_eq!(
        receipt.phase,
        3,
        "failure codes: {:?}",
        receipt
            .failure
            .as_ref()
            .map(|failure| (failure.code, failure.reason, failure.retryable))
    );
    assert_eq!(receipt.contract_version, IMPORT);
    let replay = cli
        .invoke_operation(
            &format!("http://{}", process.address),
            &fixture.capabilities["import"],
            None,
            "personal-source-key",
            "personal-source-submit",
        )
        .await;
    assert!(replay.0 && replay.2.is_empty(), "{replay:?}");
    assert_eq!(replay.1, imported.1);
    let intent = fixture.teaching(&command, &receipt);
    let identity = Uuid::now_v7();
    let wire = fixture::signed(
        &fixture.all,
        fixture::id(&fixture.all["source_actors"]["human"]),
        identity.as_bytes(),
        image_teaching_schema_registrations()[0],
        intent.encode_to_vec(),
        vec![],
    );
    let admitted = post(
        process.address,
        "/v1/homewalk/human-image-teaching-assertions",
        "engram.homewalk-human-image-teaching-admission/v1",
        &fixture.capabilities["review"],
        wire,
        None,
    )
    .await;
    assert_eq!(admitted.0, axum::http::StatusCode::OK);
    let path = format!(
        "/v2/homewalk/source-imports/{}/image-teachings/{identity}",
        Uuid::from_slice(&receipt.import_id).unwrap()
    );
    let result = post(
        process.address,
        &path,
        TEACHING,
        &fixture.capabilities["import"],
        vec![],
        None,
    )
    .await;
    assert_eq!(
        result.0,
        axum::http::StatusCode::OK,
        "teaching status {}",
        result.0
    );
    let effect: Value = serde_json::from_slice(&result.1).unwrap();
    assert_eq!(effect["phase"], "TEACHING_STORED");
    assert_eq!(effect["claim_status"], "PROPOSED");
    assert_eq!(effect["proposer_type"], "HUMAN");
    let mut admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let count: i64 = admin
        .query_one(
            "SELECT count(*) FROM engram.homewalk_consent_enrollments",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    fixture.files.assert_redacted(&process.stop());
    let retained = client::inventory(&admin).await;
    if restart_database {
        admin = crate::native_startup::cold_client::restart_owned_database(admin).await;
        assert_eq!(client::inventory(&admin).await, retained);
    }
    let mut cold = fixture.start();
    let query = fixture
        .memory(
            &cli,
            &cold,
            "personal-query",
            &["--object-name", "red camera"],
        )
        .await;
    assert!(query.0 && query.2.is_empty(), "{query:?}");
    let facts: Value = serde_json::from_slice(&query.1).unwrap();
    assert_eq!(facts["contract_version"], TEACHING);
    assert_eq!(facts["items"].as_array().unwrap().len(), 1);
    let item = &facts["items"][0];
    assert_eq!(item["effects"], effect["effects"]);
    assert_eq!(item["object_name"], "red camera");
    assert_eq!(item["place_name"], "entry cabinet");
    assert_eq!(item["claim_status"], "PROPOSED");
    assert_eq!(item["proposer_type"], "HUMAN");
    assert_eq!(item["independently_observed"], false);
    assert_eq!(item["initial_confidence"], 0.0);
    assert_eq!(
        item["world_valid_time"]["start"],
        json!({"seconds":"1780000000","nanos":123_456_789})
    );
    assert_eq!(
        item["image"]["clocks"]["source_time"]["uncertainty_ns"],
        "18446744073709551615"
    );
    assert_eq!(item["image"]["message_wire_sha256"], sha_of_intent(&intent));
    bounded::assert_evidence_contract(&fixture, &cold, item).await;
    let object = item["effects"]["object_entity_id"].as_str().unwrap();
    let assertion = identity.to_string();
    let opened_file = cli.installation.0.join("personal-teaching.mcap");
    let evidence_args = [
        "--object-id",
        object,
        "--assertion",
        &assertion,
        "--output",
        opened_file.to_str().unwrap(),
    ];
    let opened = fixture
        .memory(&cli, &cold, "personal-evidence", &evidence_args)
        .await;
    assert!(opened.0 && opened.2.is_empty(), "{opened:?}");
    assert_eq!(serde_json::from_slice::<Value>(&opened.1).unwrap(), *item);
    assert_evidence(&opened_file, intent.image.as_ref().unwrap());
    let current = cli
        .invoke_operation(
            &format!("http://{}", cold.address),
            &fixture.capabilities["import"],
            Some(Uuid::from_slice(&receipt.import_id).unwrap()),
            "personal-source-key",
            "personal-source-receipt",
        )
        .await;
    assert!(current.0 && current.2.is_empty(), "{current:?}");
    assert_eq!(current.1, imported.1);
    assert_eq!(client::inventory(&admin).await, retained);

    let consumer = consumer_control.map(|directory| {
        consumer::Consumer::prepare(
            directory.into(),
            &cli.installation.0,
            cold.address,
            &scope,
            [
                &fixture.capabilities["memory"],
                &fixture.capabilities["evidence"],
            ],
            consumer::ReadContracts {
                source: engram_core::homewalk_source_import::SourceImportContract::Personal,
                history: false,
                bounded_evidence: fixture_profile == FixtureProfile::Bounded22ba9d8,
            },
        )
    });
    if let Some(consumer) = &consumer {
        fixture
            .assert_read_window(consumer::PHASE_TIMEOUT * 2 + std::time::Duration::from_secs(10));
        consumer.checkpoint("authorized").await;
        assert_eq!(client::inventory(&admin).await, retained);
    }

    fixture.revoke("evidence").await;
    let denied_file = cli.installation.0.join("revoked-teaching.mcap");
    let denied_args = [
        "--object-id",
        object,
        "--assertion",
        &assertion,
        "--output",
        denied_file.to_str().unwrap(),
    ];
    super::refusal(
        &fixture
            .memory(&cli, &cold, "personal-evidence", &denied_args)
            .await,
        403,
    );
    assert!(!denied_file.exists());
    let still_readable = fixture
        .memory(&cli, &cold, "personal-query", &["--object-id", object])
        .await;
    assert!(
        still_readable.0 && still_readable.2.is_empty(),
        "{still_readable:?}"
    );
    fixture.revoke("memory").await;
    super::refusal(
        &fixture
            .memory(&cli, &cold, "personal-query", &["--object-id", object])
            .await,
        403,
    );
    if let Some(consumer) = &consumer {
        let after_revocation = client::inventory(&admin).await;
        consumer.checkpoint("revoked").await;
        fixture.assert_read_window(std::time::Duration::ZERO);
        assert_eq!(client::inventory(&admin).await, after_revocation);
    }
    fixture.files.assert_redacted(&cold.stop());
    let after_revocation = client::inventory(&admin).await;
    let mut cold = fixture.start();
    super::refusal(
        &fixture
            .memory(
                &cli,
                &cold,
                "personal-query",
                &["--object-name", "red camera"],
            )
            .await,
        403,
    );
    super::refusal(
        &fixture
            .memory(&cli, &cold, "personal-evidence", &denied_args)
            .await,
        403,
    );
    assert!(!denied_file.exists());
    assert_eq!(client::inventory(&admin).await, after_revocation);
    fixture.files.assert_redacted(&cold.stop());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit private original personal installation and configured receiver against disposable PostgreSQL"]
async fn personal_startup_rejects_participant_fields_and_missing_policy_without_writes() {
    let mut fixture = PersonalFixture::new().await;
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let before = client::inventory(&admin).await;
    let original = fixture.files.receiving();
    for field in ["consent_authority", "receiver_connection"] {
        let mut changed = original.clone();
        changed["native_import"][field] = original["native_import"]["document_manifest"].clone();
        fixture.files.set_receiving(&changed);
        fixture.files.assert_rejected(fixture.files.command());
        assert_eq!(client::inventory(&admin).await, before, "{field}");
    }
    for invalid in [
        "hmac",
        "missing-policy",
        "participant-corpus",
        "old-contract",
        "missing-image",
        "missing-source-choice",
    ] {
        let mut changed = original.clone();
        match invalid {
            "hmac" => {
                changed["native_import"]["installation"]["hmac_secret"] =
                    original["native_import"]["document_manifest"].clone();
            }
            "missing-policy" => {
                changed["native_import"]["installation"]
                    .as_object_mut()
                    .unwrap()
                    .remove("personal_policy");
            }
            "participant-corpus" => {
                changed["native_import"]["limits"]["max_corpus_bytes"] = 1.into();
            }
            "old-contract" => {
                changed["contract_version"] = "engram.local-homewalk-receiving/v5".into();
            }
            "missing-image" => {
                changed.as_object_mut().unwrap().remove("image_teaching");
            }
            "missing-source-choice" => {
                changed
                    .as_object_mut()
                    .unwrap()
                    .remove("personal_source_verification");
            }
            _ => unreachable!(),
        }
        fixture.files.set_receiving(&changed);
        fixture.files.assert_rejected(fixture.files.command());
        assert_eq!(client::inventory(&admin).await, before, "{invalid}");
    }
    fixture.files.set_receiving(&original);
    let mut process = Process::start(fixture.files.command());
    fixture.files.assert_redacted(&process.stop());
    assert_eq!(client::inventory(&admin).await, before);
}

fn sha_of_intent(intent: &engram_core::proto::HomewalkHumanImageTeaching) -> String {
    crate::source_import::hex(&intent.image.as_ref().unwrap().message_wire_sha256)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "explicit personal originals, public source admission and declared document budgets"]
async fn personal_documents_exceeding_policy_limits_stop_before_material_reads() {
    use engram_core::proto::{EngramErrorCode, HomewalkFailureReason};
    let cli = tokio::task::spawn_blocking(client::install_cli)
        .await
        .unwrap();
    let mut fixture = PersonalFixture::new().await;
    let mut receiving = fixture.files.receiving();
    receiving["native_import"]["limits"]["max_document_bytes"] = (8 * 1_048_576).into();
    fixture.files.set_receiving(&receiving);
    let mut bootstrap = Process::start(fixture.files.command());
    fixture.admit(&cli, &bootstrap).await;
    fixture.files.assert_redacted(&bootstrap.stop());
    let mut process = fixture.start();
    let original = fixture.assertion.clone();
    for role in [11, 12, 13] {
        fixture.assertion = original.clone();
        fixture.assertion.imported_revision = u64::try_from(role).unwrap();
        fixture
            .assertion
            .documents
            .iter_mut()
            .find(|document| document.role == role)
            .unwrap()
            .byte_count = 1_048_577;
        let mut command = fixture.admit(&cli, &process).await;
        command.imported_revision = u64::try_from(role).unwrap();
        let result = post(
            process.address,
            "/v2/homewalk/source-imports",
            IMPORT,
            &fixture.capabilities["import"],
            command.encode_to_vec(),
            Some(&format!("personal-policy-limit-{role}")),
        )
        .await;
        assert_eq!(result.0, axum::http::StatusCode::OK);
        let receipt = HomewalkSourceImportReceipt::decode(result.1.as_slice()).unwrap();
        assert_eq!(
            receipt.phase, 2,
            "role {role}: declared policy limit must stop before original size/digest mismatch"
        );
        let failure = receipt.failure.unwrap();
        assert_eq!(failure.code, EngramErrorCode::Retryable as i32);
        assert_eq!(
            failure.reason,
            HomewalkFailureReason::RuntimeUnavailable as i32
        );
        assert!(failure.retryable && receipt.verified_evidence_ids.is_empty());
    }
    fixture.files.assert_redacted(&process.stop());
}

fn assert_evidence(path: &Path, image: &engram_core::proto::HomewalkTeachingImage) {
    use engram_core::homewalk_app_inventory::decode_app_rgb_frame;
    use engram_mcap_adapter::{visit_indexed_messages, AdapterByteSha256};
    let bytes = std::fs::read(path).unwrap();
    let mut limits = crate::native_mcap_members::index_limits();
    limits.max_file_bytes = 67_108_864;
    limits.max_record_bytes = 67_108_864;
    limits.max_schema_bytes = 16_777_216;
    limits.max_message_bytes = 67_108_864;
    limits.max_decoded_chunk_bytes = 67_108_864;
    limits.max_total_decoded_chunk_bytes = 67_108_864;
    let mut matched = 0;
    visit_indexed_messages(
        &bytes,
        AdapterByteSha256::from_bytes(Sha256::digest(&bytes).into()),
        &limits,
        |fact, wire| {
            if fact.data_byte_sha256.as_bytes().as_slice() == image.message_wire_sha256 {
                matched += 1;
                let frame = decode_app_rgb_frame(wire, 67_108_864).unwrap();
                assert_eq!(
                    frame.payload_sha256().as_slice(),
                    image.pixel_payload_sha256
                );
                assert_eq!(
                    Sha256::digest(frame.header().original_wire()).as_slice(),
                    image.header_wire_sha256
                );
                assert_eq!((frame.width(), frame.height()), (image.width, image.height));
            }
            Ok::<_, ()>(())
        },
    )
    .unwrap();
    assert_eq!(matched, 1);
}

fn bounded_image_source_limits() -> engram_mcap_adapter::IndexLimits {
    let mut limits = super::image_source_limits();
    limits.max_file_bytes = 536_870_912;
    limits.max_chunks = 65_536;
    limits.max_decoded_chunk_bytes = 67_108_864;
    limits.max_total_decoded_chunk_bytes = 536_870_912;
    limits.max_message_bytes = 536_870_912;
    limits.max_metadata_records = 65_536;
    limits
}
