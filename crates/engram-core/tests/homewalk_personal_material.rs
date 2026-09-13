use engram_core::homewalk_native_material::personal::{
    verify_personal_material, PersonalMaterialConsistency, PersonalMaterialInputs,
};
use engram_core::homewalk_native_material::{NativeMaterialError as Error, NativeMaterialLimits};
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::proto::HomewalkSourceVerification;
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[path = "../../../tests/homewalk_demo/personal_original.rs"]
mod personal_original;
use personal_original::{limits, Original};

impl Original {
    fn check(&self, limits: NativeMaterialLimits) -> Result<PersonalMaterialConsistency, Error> {
        self.check_authenticated(limits, NativeSealAuthenticationInput::NotConfigured)
    }

    fn check_authenticated(
        &self,
        limits: NativeMaterialLimits,
        authentication: NativeSealAuthenticationInput<'_>,
    ) -> Result<PersonalMaterialConsistency, Error> {
        verify_personal_material(
            PersonalMaterialInputs {
                assertion_wire: &self.assertion,
                documents: std::array::from_fn(|i| self.documents[i].as_slice()),
                selected_members: &[self.mcap.as_slice()],
                authentication,
            },
            limits,
        )
    }

    fn rebind_document(&mut self, index: usize) {
        let mut assertion = HomewalkSourceVerification::decode(self.assertion.as_slice()).unwrap();
        assertion.documents[index].exact_sha256 = Sha256::digest(&self.documents[index]).to_vec();
        assertion.documents[index].byte_count = self.documents[index].len() as u64;
        if index == 0 {
            assertion.archive_sha256 = assertion.documents[index].exact_sha256.clone();
            assertion.archive_byte_count = assertion.documents[index].byte_count;
        }
        self.assertion = assertion.encode_to_vec();
    }
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn original_personal_package_composes_without_participant_corpus() {
    let original = Original::load();
    let result = original.check(limits());
    assert!(
        result.is_ok(),
        "original personal composition refused: {result:?}"
    );
    let result = result.unwrap();
    let source = result.source_material();
    assert_eq!(source.manifest().participant_ids().len(), 0);
    assert_eq!(source.manifest().session_id(), result.policy().session_id());
    assert_eq!(
        source.manifest().raw_sha256_hex(),
        "45bbc10943296f8c0d11c01cc0d0157e84009af06c8be2477ab0aa0122c41aa3"
    );
    assert_eq!(
        source.assertion_sha256().as_slice(),
        Sha256::digest(&original.assertion).as_slice()
    );
    assert_eq!(
        format!("{result:?}"),
        "PersonalMaterialConsistency([REDACTED])"
    );
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn original_personal_material_keeps_all_document_member_and_full_tree_bindings() {
    let original = Original::load();
    for index in 0..11 {
        let mut changed = original.clone();
        changed.documents[index].push(b' ');
        assert!(
            changed.check(limits()).is_err(),
            "unaltered assertion document {index}"
        );
    }
    for index in [1, 2] {
        let mut changed = original.clone();
        changed.documents[index].push(b' ');
        changed.rebind_document(index);
        assert_eq!(
            changed.check(limits()).unwrap_err(),
            Error::DocumentMismatch,
            "original archive document {index}"
        );
    }
    let mut changed = original.clone();
    changed.mcap[100] ^= 1;
    assert_eq!(changed.check(limits()).unwrap_err(), Error::MemberMismatch);
    for index in [3, 4, 5, 6, 7, 9, 10] {
        let mut changed = original.clone();
        let mut value: Value = serde_json::from_slice(&changed.documents[index]).unwrap();
        let field = match index {
            3 | 4 | 7 => "receipt_sha256",
            5 => "root_sha256",
            6 => "archive_sha256",
            _ => "operation_receipt_sha256",
        };
        assert!(value.get(field).is_some());
        value[field] = serde_json::json!("0".repeat(64));
        changed.documents[index] = serde_json::to_vec(&value).unwrap();
        changed.rebind_document(index);
        assert!(
            changed.check(limits()).is_err(),
            "rebound corrupted original document {index}"
        );
    }
}

#[test]
#[ignore = "explicit private producer3def original export/MCAP and validator29ff receipt"]
fn personal_material_preserves_aggregate_budget_and_refuses_hmac_or_participant_mode() {
    let original = Original::load();
    let mut budget = limits();
    budget.max_input_bytes = original.assertion.len()
        + original.documents.iter().map(Vec::len).sum::<usize>()
        + original.mcap.len()
        - 1;
    assert_eq!(original.check(budget).unwrap_err(), Error::ResourceLimit);
    // The first original trial also demonstrated this real 1,475,138-byte leaf
    // being refused by a 1 MiB budget; larger budget changes no production limit.
    budget = limits();
    budget.tree.max_leaf_bytes = 1_048_576;
    assert_eq!(original.check(budget).unwrap_err(), Error::ResourceLimit);
    assert_eq!(
        original
            .check_authenticated(
                limits(),
                NativeSealAuthenticationInput::Hmac {
                    expected_key_id: "synthetic-only",
                    secret: b"synthetic-only"
                }
            )
            .unwrap_err(),
        Error::AuthenticationMismatch
    );
    let mut changed = original;
    let mut assertion = HomewalkSourceVerification::decode(changed.assertion.as_slice()).unwrap();
    assertion.contract_version = "engram.homewalk-source-verification/v4".into();
    assertion.native_profile = "homewalk-2271d48-app-verification/v1".into();
    changed.assertion = assertion.encode_to_vec();
    assert_eq!(
        changed.check(limits()).unwrap_err(),
        Error::InvalidAssertion
    );
}
