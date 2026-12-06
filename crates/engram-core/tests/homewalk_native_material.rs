use engram_core::homewalk_ingest::decode_source_verification;
use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::{
    verify_aa9_native_material, verify_app_native_material, verify_native_material,
    NativeMaterialConsistency, NativeMaterialError as Error, NativeMaterialInputs,
    NativeMaterialLimits,
};
use engram_core::homewalk_native_seal::NativeSealAuthenticationInput;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn decode(encoded: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut count) = (0u32, 0u8);
    let mut output = Vec::new();
    for c in encoded.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::try_from(alphabet.iter().position(|v| *v == c).unwrap()).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push(u8::try_from((bits >> count) & 255).unwrap());
        }
    }
    output
}
fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
fn limits() -> NativeMaterialLimits {
    NativeMaterialLimits {
        max_input_bytes: 10 * 1_048_576,
        max_document_bytes: 1_048_576,
        max_corpus_bytes: 1_048_576,
        archive: NativeArchiveLimits {
            max_archive_bytes: 1_048_576,
            max_decoded_bytes: 1_048_576,
            max_members: 64,
        },
        tree: NativeTreeLimits {
            max_document_bytes: 1_048_576,
            max_json_nodes: 10_000,
            max_json_depth: 64,
            max_leaves: 64,
            max_tree_nodes: 128,
            max_parent_digests: 128,
            max_member_bytes: 1_048_576,
            max_selected_bytes: 1_048_576,
            max_leaf_bytes: 1_048_576,
        },
    }
}
struct Case {
    assertion: Vec<u8>,
    documents: Vec<Vec<u8>>,
    selected: Vec<Vec<u8>>,
    corpus: Vec<u8>,
}
impl Case {
    fn from_vector(vector: &Value) -> Self {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-composition.json"
        ))
        .unwrap();
        let bundle = if vector["scope"] == "other" {
            &fixture["other_scope"]
        } else {
            &fixture
        };
        let mut documents: Vec<_> = bundle["documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| decode(d["base64"].as_str().unwrap()))
            .collect();
        for (index, encoded) in vector["document_overrides"].as_object().unwrap() {
            documents[index.parse::<usize>().unwrap()] = decode(encoded.as_str().unwrap());
        }
        Self {
            assertion: unhex(vector["assertion_hex"].as_str().unwrap()),
            documents,
            selected: vector["selected_members_base64"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| decode(v.as_str().unwrap()))
                .collect(),
            corpus: vector["corpus_utf8"].as_str().unwrap().as_bytes().to_vec(),
        }
    }
    fn base() -> Self {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-composition.json"
        ))
        .unwrap();
        let vector: Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
        ))
        .unwrap();
        Self {
            assertion: unhex(vector["assertion_hex"].as_str().unwrap()),
            documents: fixture["documents"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| decode(d["base64"].as_str().unwrap()))
                .collect(),
            selected: vec![decode(vector["selected_member_base64"].as_str().unwrap())],
            corpus: fixture["consent_corpus_utf8"]
                .as_str()
                .unwrap()
                .as_bytes()
                .to_vec(),
        }
    }
    fn check(&self, limits: NativeMaterialLimits) -> Result<NativeMaterialConsistency, Error> {
        self.check_authenticated(limits, NativeSealAuthenticationInput::NotConfigured)
    }
    fn check_authenticated(
        &self,
        limits: NativeMaterialLimits,
        authentication: NativeSealAuthenticationInput<'_>,
    ) -> Result<NativeMaterialConsistency, Error> {
        let members: Vec<_> = self.selected.iter().map(Vec::as_slice).collect();
        verify_native_material(
            NativeMaterialInputs {
                assertion_wire: &self.assertion,
                documents: std::array::from_fn(|i| self.documents[i].as_slice()),
                selected_members: &members,
                consent_corpus: &self.corpus,
                authentication,
            },
            limits,
        )
    }
    fn total(&self) -> usize {
        self.assertion.len()
            + self.corpus.len()
            + self.documents.iter().map(Vec::len).sum::<usize>()
            + self.selected.iter().map(Vec::len).sum::<usize>()
    }
    fn rebind_document(&mut self, index: usize) {
        let mut assertion = decode_source_verification(&self.assertion).unwrap();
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
fn exact_assertion_and_all_native_material_compose_without_current_permission() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-composition.json"
    ))
    .unwrap();
    let vector: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    let assertion = unhex(vector["assertion_hex"].as_str().unwrap());
    let selected = decode(vector["selected_member_base64"].as_str().unwrap());
    let documents: Vec<_> = fixture["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| decode(d["base64"].as_str().unwrap()))
        .collect();
    let result = verify_native_material(
        NativeMaterialInputs {
            assertion_wire: &assertion,
            documents: std::array::from_fn(|i| documents[i].as_slice()),
            selected_members: &[selected.as_slice()],
            consent_corpus: fixture["consent_corpus_utf8"].as_str().unwrap().as_bytes(),
            authentication: NativeSealAuthenticationInput::NotConfigured,
        },
        limits(),
    )
    .unwrap();
    assert_eq!(
        result.manifest().session_id(),
        fixture["expected"]["native_session_id"]
    );
    assert!(!format!("{result:?}").contains("tenant:"));
}

#[test]
fn broader_owner_document_budget_does_not_expand_bounded_receipt_families() {
    let case = Case::base();
    let mut permitted = limits();
    permitted.max_document_bytes = 2 * 1_048_576;
    assert!(case.check(permitted).is_ok());
}

#[test]
fn independent_scopes_rehashed_substitutions_and_all_asserted_hashes_reach_the_real_consumer() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    for vector in vectors["cases"].as_array().unwrap() {
        let case = Case::from_vector(vector);
        assert_eq!(
            format!("{:x}", Sha256::digest(&case.assertion)),
            vector["assertion_sha256"]
        );
        let secret = vector["authentication"]["key_hex"].as_str().map(unhex);
        let authentication =
            secret
                .as_ref()
                .map_or(NativeSealAuthenticationInput::NotConfigured, |secret| {
                    NativeSealAuthenticationInput::Hmac {
                        expected_key_id: vector["authentication"]["key_id"].as_str().unwrap(),
                        secret,
                    }
                });
        let result = case.check_authenticated(limits(), authentication);
        if let Some(error) = vector["expected_error"].as_str() {
            assert!(result.is_err(), "unexpected Ok for {}", vector["name"]);
            assert_eq!(
                format!("{:?}", result.unwrap_err()),
                error,
                "{}",
                vector["name"]
            );
        } else {
            let result = result.unwrap();
            assert_eq!(
                result.assertion_sha256().as_slice(),
                Sha256::digest(&case.assertion).as_slice()
            );
            assert_eq!(
                result.corpus_sha256().as_slice(),
                Sha256::digest(&case.corpus).as_slice()
            );
            assert_eq!(
                result.assertion().source_session_id,
                result.manifest().session_id()
            );
            assert_eq!(
                result.historical_request().session_id,
                result.manifest().session_id()
            );
        }
    }
}

#[test]
fn aggregate_budget_charges_repeated_original_bytes_before_any_parsing() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    let row = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "repeated-original-member-256")
        .unwrap();
    let mut case = Case::from_vector(row);
    let mut bounded = limits();
    bounded.max_input_bytes = case.total();
    assert!(case.check(bounded).is_ok());
    bounded.max_input_bytes -= 1;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
    case.assertion[0] = 255;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
    bounded.max_input_bytes += 1;
    assert_eq!(case.check(bounded).unwrap_err(), Error::InvalidAssertion);
    bounded.max_input_bytes = 0;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn each_receipt_family_enforces_its_actual_inclusive_byte_ceiling() {
    for index in [3, 4, 8, 9] {
        let mut case = Case::base();
        case.documents[index].resize(1_048_576, b' ');
        case.rebind_document(index);
        let mut permitted = limits();
        permitted.max_document_bytes = 2 * 1_048_576;
        assert!(case.check(permitted).is_ok(), "role {}", index + 1);
        case.documents[index].push(b' ');
        case.rebind_document(index);
        assert_eq!(
            case.check(permitted).unwrap_err(),
            Error::ResourceLimit,
            "role {}",
            index + 1
        );
    }
}

#[test]
fn required_document_and_member_shapes_cannot_be_replaced_by_digest_claims() {
    let mut case = Case::base();
    case.assertion.push(255);
    assert_eq!(case.check(limits()).unwrap_err(), Error::InvalidAssertion);
    let mut case = Case::base();
    case.assertion.extend_from_slice(&[0xf8, 0x01, 0x01]);
    assert_eq!(case.check(limits()).unwrap_err(), Error::InvalidAssertion);
    let mut case = Case::base();
    case.documents[8][0] = 255;
    assert_eq!(case.check(limits()).unwrap_err(), Error::DocumentMismatch);
    case.rebind_document(8);
    assert_eq!(case.check(limits()).unwrap_err(), Error::ConsentMismatch);
    let mut case = Case::base();
    case.selected.push(case.selected[0].clone());
    assert_eq!(case.check(limits()).unwrap_err(), Error::MemberMismatch);
    case.selected.clear();
    assert_eq!(case.check(limits()).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn nested_archive_and_tree_work_limits_remain_typed_resource_failures() {
    let case = Case::base();
    let mut bounded = limits();
    bounded.archive.max_archive_bytes = case.documents[0].len();
    assert!(case.check(bounded).is_ok());
    bounded.archive.max_archive_bytes -= 1;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
    let mut bounded = limits();
    bounded.tree.max_selected_bytes = 1;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
    let mut bounded = limits();
    bounded.tree.max_json_nodes = 1;
    assert_eq!(case.check(bounded).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn complete_corpus_ceiling_cannot_be_expanded_by_owner_or_aggregate_budget() {
    let mut case = Case::base();
    case.corpus.resize(64 * 1_048_576, b' ');
    let mut permitted = limits();
    permitted.max_input_bytes = case.total() + 1;
    permitted.max_corpus_bytes = usize::MAX;
    assert!(case.check(permitted).is_ok());
    case.corpus.push(b' ');
    assert_eq!(case.check(permitted).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn manifest_artifact_privacy_cannot_be_downgraded_by_a_fully_rehashed_index() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    let retained = Case::from_vector(
        cases
            .iter()
            .find(|v| v["name"] == "member-privacy-preserved")
            .unwrap(),
    );
    let downgraded = Case::from_vector(
        cases
            .iter()
            .find(|v| v["name"] == "member-privacy-downgraded")
            .unwrap(),
    );
    assert_eq!(retained.selected, downgraded.selected);
    assert!(retained.check(limits()).is_ok());
    assert_eq!(
        downgraded.check(limits()).unwrap_err(),
        Error::MemberMismatch
    );
}

#[test]
fn native_evidence_stream_binds_manifest_identity_without_generic_artifact_duplicate() {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    let case = Case::from_vector(
        vectors["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "native-evidence-log-without-artifact-duplicate")
            .unwrap(),
    );
    let assertion = decode_source_verification(&case.assertion).unwrap();
    let archive = engram_core::homewalk_native_archive::decode_native_archive(
        &case.documents[0],
        limits().archive,
    )
    .unwrap();
    assert!(archive
        .member_by_artifact_id(&assertion.members[0].manifest_artifact_id)
        .unwrap()
        .is_none());
    let retained = case.check(limits()).unwrap();
    assert_eq!(
        retained.manifest().artifacts()[0].artifact_id(),
        assertion.members[0].manifest_artifact_id
    );
}

#[test]
fn aa9_material_is_explicit_and_preserves_complete_material_and_authentication_checks() {
    // Synthetic profile-isolation regression, not a producer or capture result.
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    for vector in vectors["cases"].as_array().unwrap() {
        let mut case = Case::from_vector(vector);
        let secret = vector["authentication"]["key_hex"].as_str().map(unhex);
        let authentication = || {
            secret
                .as_ref()
                .map_or(NativeSealAuthenticationInput::NotConfigured, |secret| {
                    NativeSealAuthenticationInput::Hmac {
                        expected_key_id: vector["authentication"]["key_id"].as_str().unwrap(),
                        secret,
                    }
                })
        };
        let check_aa9 = |case: &Case| {
            let members: Vec<_> = case.selected.iter().map(Vec::as_slice).collect();
            verify_aa9_native_material(
                NativeMaterialInputs {
                    assertion_wire: &case.assertion,
                    documents: std::array::from_fn(|i| case.documents[i].as_slice()),
                    selected_members: &members,
                    consent_corpus: &case.corpus,
                    authentication: authentication(),
                },
                limits(),
            )
        };
        assert_eq!(check_aa9(&case).unwrap_err(), Error::InvalidAssertion);
        let mut assertion = decode_source_verification(&case.assertion).unwrap();
        assertion.native_profile = "homewalk-aa9aad6-native-verification/v1".into();
        case.assertion = assertion.encode_to_vec();
        assert_eq!(check_aa9(&case).unwrap_err(), Error::InvalidAssertion);
        assertion.contract_version = "engram.homewalk-source-verification/v2".into();
        case.assertion = assertion.encode_to_vec();
        assert_eq!(
            case.check_authenticated(limits(), authentication())
                .unwrap_err(),
            Error::InvalidAssertion,
        );
        if let Some(error) = vector["expected_error"].as_str() {
            assert_eq!(
                format!("{:?}", check_aa9(&case).unwrap_err()),
                error,
                "{}",
                vector["name"],
            );
        } else {
            let material = check_aa9(&case).unwrap();
            assert_eq!(
                material.assertion().native_profile,
                assertion.native_profile
            );
            assert_eq!(
                material.assertion_sha256().as_slice(),
                Sha256::digest(&case.assertion).as_slice()
            );
        }
    }
}

#[test]
fn app_document_material_preserves_original_checks_and_requires_unsigned_native_mode() {
    // Synthetic profile-isolation regression, not a producer or capture result.
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-material.json"
    ))
    .unwrap();
    for vector in vectors["cases"].as_array().unwrap() {
        let mut case = Case::from_vector(vector);
        let secret = vector["authentication"]["key_hex"].as_str().map(unhex);
        let authentication = || {
            secret
                .as_ref()
                .map_or(NativeSealAuthenticationInput::NotConfigured, |secret| {
                    NativeSealAuthenticationInput::Hmac {
                        expected_key_id: vector["authentication"]["key_id"].as_str().unwrap(),
                        secret,
                    }
                })
        };
        let check_app = |case: &Case| {
            let members: Vec<_> = case.selected.iter().map(Vec::as_slice).collect();
            verify_app_native_material(
                NativeMaterialInputs {
                    assertion_wire: &case.assertion,
                    documents: std::array::from_fn(|i| case.documents[i].as_slice()),
                    selected_members: &members,
                    consent_corpus: &case.corpus,
                    authentication: authentication(),
                },
                limits(),
            )
        };
        assert_eq!(check_app(&case).unwrap_err(), Error::InvalidAssertion);
        let mut assertion = decode_source_verification(&case.assertion).unwrap();
        assertion.native_profile = "homewalk-8f16d1b-app-verification/v1".into();
        case.assertion = assertion.encode_to_vec();
        assert_eq!(check_app(&case).unwrap_err(), Error::InvalidAssertion);
        assertion.contract_version = "engram.homewalk-source-verification/v3".into();
        case.assertion = assertion.encode_to_vec();
        assert_eq!(
            case.check_authenticated(limits(), authentication())
                .unwrap_err(),
            Error::InvalidAssertion,
        );
        if assertion.authentication != 1 {
            assert_eq!(check_app(&case).unwrap_err(), Error::InvalidAssertion);
        } else if secret.is_some() {
            assert_eq!(check_app(&case).unwrap_err(), Error::AuthenticationMismatch);
        } else if let Some(error) = vector["expected_error"].as_str() {
            assert_eq!(
                format!("{:?}", check_app(&case).unwrap_err()),
                error,
                "{}",
                vector["name"],
            );
        } else {
            let material = check_app(&case).unwrap();
            assert_eq!(
                material.assertion().native_profile,
                assertion.native_profile
            );
            assert_eq!(
                material.assertion_sha256().as_slice(),
                Sha256::digest(&case.assertion).as_slice()
            );
        }
    }
}
