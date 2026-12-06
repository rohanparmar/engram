//! Shared opt-in original-byte fixture; its outer assertion is Engram-authored.
use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_core::proto::{
    HomewalkNativeDocument, HomewalkNativeMemberBinding, HomewalkSourceSelection,
    HomewalkSourceVerification,
};
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

fn selector(last: u8) -> HomewalkSourceSelection {
    HomewalkSourceSelection {
        event_id: vec![0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, last],
        evidence_ref_ordinal: Some(0),
    }
}

pub fn limits() -> NativeMaterialLimits {
    NativeMaterialLimits {
        max_input_bytes: 32 * 1_048_576,
        max_document_bytes: 1_048_576,
        max_corpus_bytes: 0, // Personal has no participant corpus budget or data.
        archive: NativeArchiveLimits {
            max_archive_bytes: 8 * 1_048_576,
            max_decoded_bytes: 8 * 1_048_576,
            max_members: 1024,
        },
        tree: NativeTreeLimits {
            max_document_bytes: 1_048_576,
            max_json_nodes: 100_000,
            max_json_depth: 64,
            max_leaves: 4096,
            max_tree_nodes: 8192,
            max_parent_digests: 4096,
            max_member_bytes: 8 * 1_048_576,
            max_selected_bytes: 16 * 1_048_576,
            max_leaf_bytes: 8 * 1_048_576,
        },
    }
}

#[derive(Clone)]
pub struct Original {
    pub assertion: Vec<u8>,
    pub documents: Vec<Vec<u8>>,
    pub mcap: Vec<u8>,
}

impl Original {
    pub fn load() -> Self {
        let root = std::path::PathBuf::from(
            std::env::var_os("ENGRAM_PERSONAL_DEVICE_EXPORT")
                .expect("explicit original export directory"),
        );
        let validation_path = std::env::var_os("ENGRAM_PERSONAL_MANIFEST_VALIDATION")
            .expect("explicit original validator29ff receipt");
        let mcap_path = std::env::var_os("ENGRAM_PERSONAL_ORIGINAL_MCAP")
            .expect("explicit original source MCAP");
        let read = |path: &std::path::Path, expected: &str| {
            let wire = std::fs::read(path).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&wire)), expected);
            wire
        };
        let names = [
            (
                "capture.homewalk",
                "69c73a0491b03466f0153bc7aaf6a60d26260bdb435e409ac84f21975a250e8b",
            ),
            (
                "session-manifest.json",
                "45bbc10943296f8c0d11c01cc0d0157e84009af06c8be2477ab0aa0122c41aa3",
            ),
            (
                "package-index.json",
                "9a8b8d98bb523a3528f4d1924e5011922aa357564c83f06d40e5dd1a9ba29511",
            ),
            (
                "package-seal.json",
                "e949595c15c8ca4d1ad472e352e27bbf05c44f22c702defe5086d09e79932f9e",
            ),
            (
                "package-verification.json",
                "71abe2a7f8248ed5304fbbccf444037f32383175a9b4f57c0df4acff126f1d48",
            ),
            (
                "hash-tree.json",
                "39d63a29d0b5d0736cebdfe0e5baeffa52912071a3a96fc4f1c899c7d3f12beb",
            ),
            (
                "tree-verification.json",
                "d7cb88186e74bdfe68396ca239aafee94b367c7beeb654189ad2dd8d5e9091ee",
            ),
        ];
        let mut documents = names
            .iter()
            .map(|(name, hash)| read(&root.join(name), hash))
            .collect::<Vec<_>>();
        documents.push(read(
            std::path::Path::new(&validation_path),
            "dcac7411d4315e4d8ca785364c5962937ec6c3e67c903bc5143bb079652a6cdb",
        ));
        for (name, hash) in [
            (
                "personal-device-policy.json",
                "1b745ae5adc827b6943e4321f2daa95baa3e9554ec4fced4a54ce312b72b12ca",
            ),
            (
                "personal-device-export-receipt.json",
                "36996065f9e440e5ffc35e535819938d9ebd58284a2e5f3dd3d82255edb23c90",
            ),
            (
                "privacy-export-receipt.json",
                "db955a8f1fc38bb8ade55ba970228dd45654619c9878ac2e9a6dd5956106457c",
            ),
        ] {
            documents.push(read(&root.join(name), hash));
        }
        let mcap = read(
            std::path::Path::new(&mcap_path),
            "89b212e2770ce52ca9f8745aa364bd1d725ac65f75ee5ae7dad39cbe96d7c266",
        );
        Self {
            assertion: Self::synthetic_assertion(&documents, &mcap),
            documents,
            mcap,
        }
    }

    fn synthetic_assertion(documents: &[Vec<u8>], mcap: &[u8]) -> Vec<u8> {
        // Assertion belongs to this Engram test; only the listed documents and
        // MCAP are original producer bytes. No Event signature/authority claimed.
        let mut assertion = HomewalkSourceVerification::decode(
            include_bytes!(
                "../../fixtures/homewalk/v1/fixtures/app-source-2271d48/synthetic-assertion.binpb"
            )
            .as_slice(),
        )
        .unwrap();
        let manifest: Value = serde_json::from_slice(&documents[1]).unwrap();
        let index: Value = serde_json::from_slice(&documents[2]).unwrap();
        let seal: Value = serde_json::from_slice(&documents[3]).unwrap();
        let verification: Value = serde_json::from_slice(&documents[4]).unwrap();
        let tree: Value = serde_json::from_slice(&documents[5]).unwrap();
        let hash = |value: &Value, key: &str| unhex(value[key].as_str().unwrap());
        assertion.contract_version = "engram.homewalk-source-verification/v5".into();
        assertion.native_profile = "homewalk-3def75f-personal-verification/v1".into();
        assertion.source_session_id = manifest["session_id"].as_str().unwrap().into();
        assertion.archive_sha256 = Sha256::digest(&documents[0]).to_vec();
        assertion.archive_byte_count = documents[0].len() as u64;
        assertion.manifest_self_sha256 = hash(&manifest, "manifest_sha256");
        assertion.index_self_sha256 = hash(&index, "index_sha256");
        assertion.logical_root_sha256 = hash(&index, "content_sha256");
        assertion.content_merkle_root_sha256 = hash(&tree, "content_root_sha256");
        assertion.final_merkle_root_sha256 = hash(&tree, "root_sha256");
        assertion.tree_sha256 = hash(&tree, "tree_sha256");
        assertion.seal_receipt_sha256 = hash(&seal, "receipt_sha256");
        assertion.verification_receipt_sha256 = hash(&verification, "receipt_sha256");
        assertion.documents = documents
            .iter()
            .zip([1, 2, 3, 4, 5, 6, 7, 8, 11, 12, 13])
            .map(|(wire, role)| HomewalkNativeDocument {
                role,
                source: Some(selector(u8::try_from(role).unwrap())),
                exact_sha256: Sha256::digest(wire).to_vec(),
                byte_count: wire.len() as u64,
            })
            .collect();
        let artifact = manifest["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["role"] == "EVIDENCE_LOG")
            .unwrap();
        assertion.members = vec![HomewalkNativeMemberBinding {
            source: Some(selector(30)),
            manifest_artifact_id: artifact["artifact_id"].as_str().unwrap().into(),
            exact_sha256: Sha256::digest(mcap).to_vec(),
            byte_count: mcap.len() as u64,
        }];
        assertion.encode_to_vec()
    }
}
