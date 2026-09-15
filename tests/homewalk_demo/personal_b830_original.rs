//! Separately pinned b830 originals; its outer assertion is Engram-authored.
//! Producer b830c82, validator b830c82, publication 6ee6017; never source authority.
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
            std::env::var_os("ENGRAM_PERSONAL_B830C82_EXPORT")
                .expect("explicit original export directory"),
        );
        let validation_path = std::env::var_os("ENGRAM_PERSONAL_B830C82_MANIFEST_VALIDATION")
            .expect("explicit original b830 validator receipt");
        let mcap_path = std::env::var_os("ENGRAM_PERSONAL_B830C82_ORIGINAL_MCAP")
            .expect("explicit original source MCAP");
        let read = |path: &std::path::Path, expected: &str| {
            let wire = std::fs::read(path).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&wire)), expected);
            wire
        };
        let names = [
            (
                "capture.homewalk",
                "2766e60f78f0736470b83a022e3838467c0d798edaa4d1576ce39d939ee5f65a",
            ),
            (
                "session-manifest.json",
                "cb388511b6daa1588cd493a7b30cdbcc7b735025af2ffe93251c9899e31daba5",
            ),
            (
                "package-index.json",
                "4e9264e6b12fc58d3df5f01752394326c7587a3bde8e0f280c10ecc03775839f",
            ),
            (
                "package-seal.json",
                "84e551d4c469152041616d89849e187f3d523c8b17bd30515c3074fe27a2842a",
            ),
            (
                "package-verification.json",
                "8fcd0a2734644b6015f3dc282eaacec888a82dbc43220b07aae77bf8b5cc3c12",
            ),
            (
                "hash-tree.json",
                "2e03ff7c363241b187f9b5573d459ce974367d319cc9015779ade5d7048f3dc6",
            ),
            (
                "tree-verification.json",
                "d0ee0a3e800b54e65be49111f24cb119025f3a1d229fa36e7513bd86adb6e6ed",
            ),
        ];
        let mut documents = names
            .iter()
            .map(|(name, hash)| read(&root.join(name), hash))
            .collect::<Vec<_>>();
        documents.push(read(
            std::path::Path::new(&validation_path),
            "e4d6b440e63f5ec11dc6e043b7c75d2525f8b39fc3efd56d45b82f3dea91c1be",
        ));
        for (name, hash) in [
            (
                "personal-device-policy.json",
                "5d18cc36b9bf9eb27c63c02186cd96c8d7fe26d64e07eeb951c6f3cbf18c1d6d",
            ),
            (
                "personal-device-export-receipt.json",
                "87dd277878a6d503a9afb63c1cf41695ca85289c9ebe942264421a350e0c0e80",
            ),
            (
                "privacy-export-receipt.json",
                "40be5b419e43b9767362bab8a2fecfc79be1974843300ab20bbbaf1c54b2efaf",
            ),
        ] {
            documents.push(read(&root.join(name), hash));
        }
        let mcap = read(
            std::path::Path::new(&mcap_path),
            "1197db7bcf32d897ffcf6048a58d72c4cc7422551560b970fd9b57250a62c638",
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
        let mut assertion = HomewalkSourceVerification::decode(include_bytes!("../../specs/homewalk-demo/v1/fixtures/app-source-2271d48/synthetic-assertion.binpb").as_slice()).unwrap();
        let manifest: Value = serde_json::from_slice(&documents[1]).unwrap();
        let index: Value = serde_json::from_slice(&documents[2]).unwrap();
        let seal: Value = serde_json::from_slice(&documents[3]).unwrap();
        let verification: Value = serde_json::from_slice(&documents[4]).unwrap();
        let tree: Value = serde_json::from_slice(&documents[5]).unwrap();
        let hash = |value: &Value, key: &str| unhex(value[key].as_str().unwrap());
        assertion.contract_version = "engram.homewalk-source-verification/v6".into();
        assertion.native_profile = "homewalk-b830c82-personal-verification/v1".into();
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
