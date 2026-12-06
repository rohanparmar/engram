//! Separately pinned bounded originals; its outer assertion is Engram-authored.
//! Producer22ba9d8, validatorba715806, publication0f2c467; never source authority.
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
        max_input_bytes: 2 * 1024 * 1_048_576,
        max_document_bytes: 256 * 1_048_576,
        max_corpus_bytes: 0, // Personal has no participant corpus budget or data.
        archive: NativeArchiveLimits {
            max_archive_bytes: 1024 * 1_048_576,
            max_decoded_bytes: 1024 * 1_048_576,
            max_members: 65_536,
        },
        tree: NativeTreeLimits {
            max_document_bytes: 256 * 1_048_576,
            max_json_nodes: 4_000_000,
            max_json_depth: 64,
            max_leaves: 131_071,
            max_tree_nodes: 262_143,
            max_parent_digests: 1_000_000,
            max_member_bytes: 1024 * 1_048_576,
            max_selected_bytes: 2 * 1024 * 1_048_576,
            max_leaf_bytes: 1024 * 1_048_576,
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
            std::env::var_os("ENGRAM_PERSONAL_BOUNDED_EXPORT")
                .expect("explicit original export directory"),
        );
        let validation_path = std::env::var_os("ENGRAM_PERSONAL_BOUNDED_MANIFEST_VALIDATION")
            .expect("explicit original ba715806 validator receipt");
        let mcap_path = std::env::var_os("ENGRAM_PERSONAL_BOUNDED_ORIGINAL_MCAP")
            .expect("explicit original source MCAP");
        let read = |path: &std::path::Path, expected: &str| {
            let wire = std::fs::read(path).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(&wire)), expected);
            wire
        };
        let names = [
            (
                "capture.homewalk",
                "d633d5559cfa45ab67600edd14e32bdc80e86980bb6a56c74b882cfc8976c802",
            ),
            (
                "session-manifest.json",
                "58d3771713206bde0e3340e8325085095634a0802f41055cb45b93ac77352907",
            ),
            (
                "package-index.json",
                "798b2f7b83095f44cdd9ac35f7bef7714846c56b7862f3521afb5b968a331d21",
            ),
            (
                "package-seal.json",
                "e750436e41ac8997f03b6c097a2dd75662fe9c877143ea543f814ddbfa917c7d",
            ),
            (
                "package-verification.json",
                "a3c23edeffd66bde173043cfd047537c046ce3d4566e47de47da5836df17bc6a",
            ),
            (
                "hash-tree.json",
                "6a5b157c3c24d6f9393a85994bc9068e4d8d438b6c9437928b16f92040ea8cf9",
            ),
            (
                "tree-verification.json",
                "c0f81d8ef683a71288be3fe99426c59870814b5d57a1c642c4f85f48fbc1a559",
            ),
        ];
        let mut documents = names
            .iter()
            .map(|(name, hash)| read(&root.join(name), hash))
            .collect::<Vec<_>>();
        documents.push(read(
            std::path::Path::new(&validation_path),
            "fa3fe71318b86d89d6af41b53c31fd31b0dc2c3386777aba7f7a8c2d48264c54",
        ));
        for (name, hash) in [
            (
                "personal-device-policy.json",
                "2db95a7e0c141ff7b44d17be6fd642040f2a6883f30e5357dee3fa0937828a9d",
            ),
            (
                "personal-device-export-receipt.json",
                "29a784aa327768faffe76d843d6f8c0e40129c17b449caaf41f56f08f24fd4fa",
            ),
            (
                "privacy-export-receipt.json",
                "2879ed597bda0558d575d223d129bfda2ba4db393a6713b9d7d7cdaaaa379cd4",
            ),
        ] {
            documents.push(read(&root.join(name), hash));
        }
        let mcap = read(
            std::path::Path::new(&mcap_path),
            "4a927558c139511e7178ea436a1d836b56b5ef5b05285464b5904720de2516ef",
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
        assertion.contract_version = "engram.homewalk-source-verification/v7".into();
        assertion.native_profile = "homewalk-22ba9d8-personal-bounded-verification/v1".into();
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
