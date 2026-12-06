use engram_core::homewalk_native_consent::{
    decode_consent_corpus, evaluate_consistency, validate_authority_identity, ConsentRequest,
    NativeConsentError,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fmt::Write;

fn vectors() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-consent.json"
    ))
    .unwrap()
}

#[test]
fn authority_identity_consistency_is_intrinsic_and_never_a_use_permit() {
    let site = "hw:v2:site:00000000000000000000000000000000:11111111111111111111111111111111";
    let participant =
        "hw:v2:participant:11111111111111111111111111111111:22222222222222222222222222222222";
    let representative =
        "hw:v2:participant:11111111111111111111111111111111:33333333333333333333333333333333";
    for method in [
        "IN_APP_CONFIRMATION",
        "SIGNED_FORM",
        "FORMAL_RECORDED_ATTESTATION",
    ] {
        assert_eq!(
            validate_authority_identity(participant, "SELF", method, participant, site),
            Ok(())
        );
        for basis in ["AUTHORIZED_REPRESENTATIVE", "GUARDIAN", "LEGAL_ORDER"] {
            assert_eq!(
                validate_authority_identity(representative, basis, method, participant, site),
                Ok(())
            );
            assert_eq!(
                validate_authority_identity(participant, basis, method, participant, site),
                Err(NativeConsentError::InvalidRecord)
            );
        }
        assert_eq!(
            validate_authority_identity(representative, "SELF", method, participant, site),
            Err(NativeConsentError::InvalidRecord)
        );
    }
    for (authority, basis, method, error) in [
        (
            participant,
            "UNKNOWN",
            "IN_APP_CONFIRMATION",
            NativeConsentError::InvalidRecord,
        ),
        (
            participant,
            "SELF",
            "UNKNOWN",
            NativeConsentError::InvalidRecord,
        ),
        (
            "not-a-native-participant",
            "SELF",
            "IN_APP_CONFIRMATION",
            NativeConsentError::ScopeMismatch,
        ),
        (
            "hw:v2:participant:44444444444444444444444444444444:33333333333333333333333333333333",
            "GUARDIAN",
            "SIGNED_FORM",
            NativeConsentError::ScopeMismatch,
        ),
        (
            "hw:v2:participant:11111111111111111111111111111111:00000000000000000000000000000000",
            "GUARDIAN",
            "SIGNED_FORM",
            NativeConsentError::ScopeMismatch,
        ),
        (
            "hw:v2:participant:00000000000000000000000000000000:33333333333333333333333333333333",
            "GUARDIAN",
            "SIGNED_FORM",
            NativeConsentError::ScopeMismatch,
        ),
    ] {
        assert_eq!(
            validate_authority_identity(authority, basis, method, participant, site),
            Err(error)
        );
    }
}

#[test]
fn supplied_corpus_reproduces_historical_receipt_without_current_authority() {
    let vector: Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-consent.json"
    ))
    .unwrap();
    let wire = serde_json::to_vec(&vector["corpus"]).unwrap();
    let corpus = decode_consent_corpus(&wire, wire.len()).unwrap();
    let request: ConsentRequest = serde_json::from_value(vector["request"].clone()).unwrap();
    let result = evaluate_consistency(&corpus, &request).unwrap();
    let receipt: Value = serde_json::from_slice(result.canonical_receipt_bytes()).unwrap();
    assert_eq!(receipt, vector["expected_receipt"]);
    assert!(!format!("{corpus:?} {result:?}").contains("person-0001"));
}

#[test]
fn historical_evaluation_matches_all_independent_python_decisions() {
    for case in vectors()["evaluation_cases"].as_array().unwrap() {
        let raw = case["corpus_utf8"].as_str().unwrap().as_bytes();
        let corpus = decode_consent_corpus(raw, raw.len()).unwrap();
        let request = serde_json::from_value(case["request"].clone()).unwrap();
        match evaluate_consistency(&corpus, &request) {
            Ok(evaluation) => {
                assert_eq!(case["expected"], "CONSISTENT", "{}", case["name"]);
                let receipt: Value =
                    serde_json::from_slice(evaluation.canonical_receipt_bytes()).unwrap();
                assert_eq!(receipt, case["expected_receipt"], "{}", case["name"]);
                assert_eq!(
                    evaluation.receipt_sha256_hex(),
                    receipt["operation_receipt_sha256"].as_str().unwrap()
                );
                assert_eq!(
                    evaluation.participant_ids().len(),
                    request.participant_ids.len()
                );
                assert_eq!(
                    evaluation.selected_consent_sha256().len(),
                    request.participant_ids.len()
                );
            }
            Err(error) => assert_eq!(
                format!("{error:?}"),
                case["expected"].as_str().unwrap(),
                "{}",
                case["name"]
            ),
        }
    }
}

#[test]
fn actual_collection_endpoints_match_independent_complete_document_hashes() {
    let fixtures = vectors();
    for case in fixtures["endpoint_cases"].as_array().unwrap() {
        let count = usize::try_from(case["count"].as_u64().unwrap()).unwrap();
        let kind = case["kind"].as_str().unwrap();
        let mut value = fixtures["corpus"].clone();
        match kind {
            "participants" => {
                let person = value["participants"][0].clone();
                value["participants"] = (1..=count)
                    .map(|n| {
                        let mut p = person.clone();
                        p["participant_id"] =
                            format!("hw:v2:participant:{}:{n:032x}", "1".repeat(32)).into();
                        p["alias"]["value"] = format!("person-{n:04}").into();
                        p
                    })
                    .collect();
                value["consents"] = json!([]);
                value["revocations"] = json!([]);
            }
            "consents" => {
                let consent = value["consents"][0].clone();
                value["consents"] = (1..=count)
                    .map(|n| {
                        let mut c = consent.clone();
                        c["consent_id"] = format!("consent:grant-{n:04}").into();
                        c
                    })
                    .collect();
                value["revocations"] = json!([]);
            }
            "revocations" => {
                value["revocations"] = vec![value["revocations"][0].clone(); count].into();
            }
            "zones" => {
                value["consents"][0]["sensitive_zone_rules"] = (0..count).map(|n| json!({"zone_id":format!("zone:synthetic-{n:04}"),"decision":"ALLOW","reason":"synthetic fixture"})).collect();
            }
            _ => {
                value[kind.strip_suffix("_lineage").unwrap()][0]["parent_lineage_sha256"] = (0
                    ..count)
                    .map(|n| Value::String(format!("{n:064x}")))
                    .collect();
            }
        }
        rebind(&mut value);
        let raw = canonical(&value);
        assert_eq!(
            hash(&raw),
            case["raw_sha256"].as_str().unwrap(),
            "{kind}/{count}"
        );
        assert_eq!(
            raw.len(),
            usize::try_from(case["bytes"].as_u64().unwrap()).unwrap()
        );
        assert_eq!(
            decode_consent_corpus(&raw, raw.len()).is_ok(),
            case["accepted"].as_bool().unwrap(),
            "{kind}/{count}"
        );
    }
}

#[test]
fn native_numeric_and_signed_zero_hash_material_is_not_rounded_or_rewritten() {
    for case in vectors()["numeric_cases"].as_array().unwrap() {
        let raw = case["corpus_utf8"].as_str().unwrap().as_bytes();
        assert_eq!(hash(raw), case["raw_sha256"].as_str().unwrap());
        assert_eq!(
            decode_consent_corpus(raw, raw.len()).is_ok(),
            case["accepted"].as_bool().unwrap(),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn independently_rehashed_outer_records_do_not_mask_each_native_hash_guard() {
    for case in vectors()["integrity_cases"].as_array().unwrap() {
        let raw = case["corpus_utf8"].as_str().unwrap().as_bytes();
        assert_eq!(
            format!("{:?}", decode_consent_corpus(raw, raw.len()).unwrap_err()),
            "HashMismatch",
            "{}",
            case["name"]
        );
    }
}

#[test]
fn every_present_version_guard_rejects_independently_rehashed_unsupported_records() {
    let fixture = vectors();
    let cases = fixture["version_cases"].as_array().unwrap();
    assert_eq!(cases.len(), 63);
    for case in cases {
        let path = case["path"].as_str().unwrap();
        let mut value = fixture["corpus"].clone();
        if let Some(replacement) = case.get("replacement") {
            *value.pointer_mut(path).unwrap() = replacement.clone();
        } else {
            let (parent, field) = path.rsplit_once('/').unwrap();
            value
                .pointer_mut(parent)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(field);
        }
        rebind(&mut value);
        let raw = canonical(&value);
        assert_eq!(
            hash(&raw),
            case["raw_sha256"].as_str().unwrap(),
            "{}",
            case["name"]
        );
        assert_eq!(raw.len() as u64, case["bytes"].as_u64().unwrap());
        let expected = match case["expected"].as_str().unwrap() {
            "CONSISTENT" => Ok(()),
            "UnsupportedVersion" => Err(NativeConsentError::UnsupportedVersion),
            "InvalidRecord" => Err(NativeConsentError::InvalidRecord),
            unexpected => panic!("unexpected version oracle result: {unexpected}"),
        };
        assert_eq!(
            decode_consent_corpus(&raw, raw.len()).map(|_| ()),
            expected,
            "{}",
            case["name"]
        );
    }
}

#[test]
fn actual_64_mib_receiving_ceiling_is_inclusive() {
    let mut raw = canonical(&vectors()["corpus"]);
    raw.resize(64 * 1024 * 1024, b' ');
    assert!(decode_consent_corpus(&raw, usize::MAX).is_ok());
    raw.push(b' ');
    assert_eq!(
        format!("{:?}", decode_consent_corpus(&raw, usize::MAX).unwrap_err()),
        "ResourceLimit"
    );
}

#[test]
fn byte_budget_is_inclusive_and_never_confers_current_authority() {
    let value = vectors()["corpus"].clone();
    let raw = canonical(&value);
    let corpus = decode_consent_corpus(&raw, raw.len()).unwrap();
    assert_eq!(corpus.exact_bytes(), raw);
    assert_eq!(corpus.raw_sha256_hex(), hash(&raw));
    assert_eq!(
        (
            corpus.participant_count(),
            corpus.consent_count(),
            corpus.revocation_count()
        ),
        (1, 1, 1)
    );
    assert_eq!(
        corpus.participant_ids().collect::<Vec<_>>(),
        vec![value["participants"][0]["participant_id"].as_str().unwrap()]
    );
    assert!(decode_consent_corpus(&raw, raw.len() - 1).is_err());
    assert!(decode_consent_corpus(&raw, 0).is_err());
    assert!(decode_consent_corpus(&[], usize::MAX).is_err());
    let padded = [raw.as_slice(), b"\n"].concat();
    assert!(decode_consent_corpus(&padded, raw.len()).is_err());
    assert_ne!(
        decode_consent_corpus(&padded, padded.len())
            .unwrap()
            .raw_sha256_hex(),
        corpus.raw_sha256_hex()
    );
}

#[test]
fn missing_unknown_duplicate_fields_and_every_hash_family_fail_closed() {
    let value = vectors()["corpus"].clone();
    for path in [
        "",
        "/participants/0",
        "/participants/0/alias",
        "/consents/0",
        "/consents/0/authority",
        "/consents/0/retention",
        "/consents/0/sensitive_zone_rules/0",
        "/revocations/0",
        "/revocations/0/authority",
        "/revocations/0/audit",
        "/revocations/0/deletion_workflow",
    ] {
        for key in value.pointer(path).unwrap().as_object().unwrap().keys() {
            let mut missing = value.clone();
            missing
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            let raw = canonical(&missing);
            assert!(
                decode_consent_corpus(&raw, raw.len()).is_err(),
                "{path}/{key}"
            );
        }
        let mut unknown = value.clone();
        unknown.pointer_mut(path).unwrap()["current_authority"] = true.into();
        rebind(&mut unknown);
        let raw = canonical(&unknown);
        assert!(decode_consent_corpus(&raw, raw.len()).is_err(), "{path}");
    }
    let text = String::from_utf8(canonical(&value)).unwrap();
    for field in [
        "\"scope\":\"SESSION\"",
        "\"state\":\"GRANTED\"",
        "\"mode\":\"APPEND_ONLY\"",
    ] {
        let duplicate = text.replacen(field, &format!("{field},{field}"), 1);
        assert!(decode_consent_corpus(duplicate.as_bytes(), duplicate.len()).is_err());
    }
    for path in [
        "/participants/0/alias/alias_sha256",
        "/participants/0/participant_record_sha256",
        "/consents/0/participant_record_sha256",
        "/consents/0/consent_record_sha256",
        "/consents/0/operation_receipt_sha256",
        "/revocations/0/consent_record_sha256",
        "/revocations/0/audit/event_sha256",
        "/revocations/0/audit/new_audit_head_sha256",
        "/revocations/0/deletion_workflow/deletion_request_id",
        "/revocations/0/deletion_workflow/request_receipt_sha256",
        "/revocations/0/revocation_record_sha256",
        "/revocations/0/operation_receipt_sha256",
    ] {
        let mut changed = value.clone();
        *changed.pointer_mut(path).unwrap() = "0".repeat(64).into();
        let raw = canonical(&changed);
        assert!(decode_consent_corpus(&raw, raw.len()).is_err(), "{path}");
    }
}

#[test]
fn resigned_semantic_counterexamples_are_not_accepted_by_hash_consistency() {
    let value = vectors()["corpus"].clone();
    for (path, replacement) in [
        ("/participants/0/consent_inference_prohibited", json!(false)),
        ("/participants/0/alias/value", json!("A-secret-name")),
        ("/participants/0/degraded_state", json!("unexpected")),
        ("/participants/0/privacy_label", json!("PUBLIC")),
        ("/consents/0/authority/basis", json!("GUARDIAN")),
        ("/consents/0/authority/assertion_type", json!("INFERRED")),
        (
            "/consents/0/authority/asserted_at_utc",
            json!("2026-01-01T00:00:00.000001Z"),
        ),
        ("/consents/0/created_at_utc", json!("2025-12-31T23:59:59Z")),
        ("/consents/0/expires_at_utc", json!("2026-01-01T00:00:00Z")),
        (
            "/consents/0/retention/expires_at_utc",
            json!("2027-01-01T00:00:00.000001Z"),
        ),
        (
            "/consents/0/allowed_purposes",
            json!(["RECONSTRUCTION", "EXPORT"]),
        ),
        (
            "/consents/0/recording_modalities",
            json!(["RGB_VIDEO", "RGB_VIDEO"]),
        ),
        ("/consents/0/sensitive_zone_rules/0/reason", json!("")),
        ("/revocations/0/scope", json!("PURPOSES")),
        ("/revocations/0/block_operations", json!(["EXPORT"])),
        ("/revocations/0/audit/mode", json!("REPLACE")),
        ("/revocations/0/deletion_workflow/state", json!("DELETED")),
        (
            "/revocations/0/deletion_workflow/requested_at_utc",
            json!("2026-05-31T23:59:59Z"),
        ),
        (
            "/revocations/0/effective_at_utc",
            json!("2025-12-31T23:59:59Z"),
        ),
        (
            "/consents/0/authority/asserted_at_utc",
            json!("0001-01-01T00:00:00+00:01"),
        ),
        (
            "/revocations/0/created_at_utc",
            json!("9999-12-31T23:59:59-00:01"),
        ),
        ("/consents/0/created_at_utc", json!("2026-01-01T00:00:00z")),
    ] {
        let mut changed = value.clone();
        *changed.pointer_mut(path).unwrap() = replacement;
        rebind(&mut changed);
        let raw = canonical(&changed);
        assert!(decode_consent_corpus(&raw, raw.len()).is_err(), "{path}");
    }
}

#[test]
fn scope_duplicate_alias_record_order_and_exact_consent_links_are_required() {
    let fixture = vectors();
    let mut cases = Vec::new();
    let mut cross_site = fixture["corpus"].clone();
    cross_site["consents"][0]["site_id"] =
        format!("hw:v2:site:{}:{}", "0".repeat(32), "3".repeat(32)).into();
    cases.push(cross_site);
    let mut duplicate = fixture["corpus"].clone();
    let repeated_person = duplicate["participants"][0].clone();
    duplicate["participants"]
        .as_array_mut()
        .unwrap()
        .push(repeated_person);
    cases.push(duplicate);
    let mut order = fixture["corpus"].clone();
    let mut later = order["consents"][0].clone();
    later["consent_id"] = "consent:grant-0002".into();
    order["consents"].as_array_mut().unwrap().insert(0, later);
    cases.push(order);
    let mut lineage = fixture["corpus"].clone();
    lineage["revocations"][0]["parent_lineage_sha256"]
        .as_array_mut()
        .unwrap()
        .reverse();
    cases.push(lineage);
    for mut value in cases {
        rebind(&mut value);
        let raw = canonical(&value);
        assert!(decode_consent_corpus(&raw, raw.len()).is_err());
    }
    let raw = canonical(&fixture["corpus"]);
    let corpus = decode_consent_corpus(&raw, raw.len()).unwrap();
    for field in ["tenant_id", "site_id", "session_id"] {
        let mut request = fixture["request"].clone();
        request[field] = "outside supplied corpus".into();
        let request = serde_json::from_value(request).unwrap();
        assert_eq!(
            format!("{:?}", evaluate_consistency(&corpus, &request).unwrap_err()),
            "ScopeMismatch"
        );
    }
}

// Independent Rust fixture construction is cross-checked against complete Python
// raw SHA-256 values before every boundary assertion. It is not the production encoder.
fn canonical(value: &Value) -> Vec<u8> {
    let mut value = value.clone();
    value.sort_all_objects();
    let rendered = serde_json::to_string(&value).unwrap();
    let mut ascii = String::new();
    for c in rendered.chars() {
        if c.is_ascii() && c <= '~' {
            ascii.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                write!(ascii, "\\u{unit:04x}").unwrap();
            }
        }
    }
    ascii.into_bytes()
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn stripped(value: &Value, fields: &[&str]) -> Value {
    let mut result = value.clone();
    for field in fields {
        result.as_object_mut().unwrap().remove(*field);
    }
    result
}
fn domain(prefix: &[u8], fields: &[&str]) -> String {
    let mut bytes = prefix.to_vec();
    for (index, field) in fields.iter().enumerate() {
        if index != 0 {
            bytes.push(0);
        }
        bytes.extend_from_slice(field.as_bytes());
    }
    hash(&bytes)
}
fn rebind(corpus: &mut Value) {
    for p in corpus["participants"].as_array_mut().unwrap() {
        let identity = json!({"tenant_id":p["tenant_id"],"site_id":p["site_id"],"session_id":p["session_id"],"participant_id":p["participant_id"],"alias":p["alias"]["value"]});
        p["alias"]["alias_sha256"] = hash(
            &[
                b"homewalk-participant-alias\0v1\0".as_slice(),
                &canonical(&identity),
            ]
            .concat(),
        )
        .into();
        p["participant_record_sha256"] =
            hash(&canonical(&stripped(p, &["participant_record_sha256"]))).into();
    }
    let people = corpus["participants"].clone();
    for c in corpus["consents"].as_array_mut().unwrap() {
        if let Some(p) = people
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["participant_id"] == c["participant_id"])
        {
            c["participant_record_sha256"] = p["participant_record_sha256"].clone();
        }
        c["consent_record_sha256"] = hash(&canonical(&stripped(
            c,
            &["consent_record_sha256", "operation_receipt_sha256"],
        )))
        .into();
        c["operation_receipt_sha256"] = domain(
            b"homewalk-explicit-consent\0v1\0",
            &[
                c["consent_record_sha256"].as_str().unwrap(),
                c["authority"]["verification_receipt_sha256"]
                    .as_str()
                    .unwrap(),
            ],
        )
        .into();
    }
    let consents = corpus["consents"].clone();
    rebind_revocations(corpus, &consents);
}

fn rebind_revocations(corpus: &mut Value, consents: &Value) {
    for r in corpus["revocations"].as_array_mut().unwrap() {
        if let Some(c) = consents
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["consent_id"] == r["consent_id"])
        {
            r["consent_record_sha256"] = c["consent_record_sha256"].clone();
        }
        let mut event = stripped(r, &["revocation_record_sha256", "operation_receipt_sha256"]);
        event["audit"] = stripped(&event["audit"], &["event_sha256", "new_audit_head_sha256"]);
        event["deletion_workflow"] = stripped(
            &event["deletion_workflow"],
            &["deletion_request_id", "request_receipt_sha256"],
        );
        r["audit"]["event_sha256"] = hash(
            &[
                b"homewalk-consent-revocation-event\0v1\0".as_slice(),
                &canonical(&event),
            ]
            .concat(),
        )
        .into();
        r["audit"]["new_audit_head_sha256"] = domain(
            b"homewalk-consent-audit-head\0v1\0",
            &[
                r["audit"]["prior_audit_head_sha256"].as_str().unwrap(),
                r["audit"]["event_sha256"].as_str().unwrap(),
            ],
        )
        .into();
        r["deletion_workflow"]["deletion_request_id"] = format!(
            "deletion:sha256:{}",
            domain(
                b"homewalk-consent-deletion-request\0v1\0",
                &[r["audit"]["event_sha256"].as_str().unwrap()]
            )
        )
        .into();
        r["deletion_workflow"]["request_receipt_sha256"] = domain(
            b"homewalk-deletion-queue\0v1\0",
            &[
                r["deletion_workflow"]["deletion_request_id"]
                    .as_str()
                    .unwrap(),
                r["participant_id"].as_str().unwrap(),
            ],
        )
        .into();
        r["revocation_record_sha256"] = hash(&canonical(&stripped(
            r,
            &["revocation_record_sha256", "operation_receipt_sha256"],
        )))
        .into();
        r["operation_receipt_sha256"] = domain(
            b"homewalk-consent-revocation\0v1\0",
            &[
                r["revocation_record_sha256"].as_str().unwrap(),
                r["deletion_workflow"]["request_receipt_sha256"]
                    .as_str()
                    .unwrap(),
            ],
        )
        .into();
    }
}
