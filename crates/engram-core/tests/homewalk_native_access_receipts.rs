use engram_core::homewalk_native_access_receipts::NativeAccessReceiptError as Error;
use engram_core::homewalk_native_access_receipts::{decode_consent_receipt, decode_export_receipt};
use serde_json::Value;
use std::fmt::Write;

fn hex(value: &[u8]) -> String {
    let mut output = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(output, "{byte:02x}").unwrap();
    }
    output
}

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-access-receipts.json"
    ))
    .unwrap()
}

fn parse(family: &str, wire: &[u8], budget: usize) -> Result<(), Error> {
    match family {
        "consent" => decode_consent_receipt(wire, budget).map(|_| ()),
        "export" => decode_export_receipt(wire, budget).map(|_| ()),
        _ => panic!("unknown fixture family"),
    }
}

#[test]
fn historical_native_access_receipts_preserve_independent_hashes_without_current_authority() {
    let fixture = fixture();
    for case in fixture["cases"].as_array().unwrap() {
        let wire = case["wire"].as_str().unwrap().as_bytes();
        match case["family"].as_str().unwrap() {
            "consent" => {
                let receipt = decode_consent_receipt(wire, wire.len()).unwrap();
                assert_eq!(hex(receipt.exact_sha256()), case["exact_sha256"]);
                assert_eq!(receipt.receipt_sha256(), case["operation_receipt_sha256"]);
                assert_eq!(receipt.operation_id(), case["operation_id"]);
                let document: Value = serde_json::from_slice(wire).unwrap();
                assert_eq!(receipt.purpose(), document["purpose"]);
                assert_eq!(
                    receipt.participant_ids().len(),
                    document["participant_ids"].as_array().unwrap().len()
                );
                assert_eq!(receipt.zone_id(), document["zone_id"]);
                assert_eq!(receipt.planned_at_utc(), document["planned_at_utc"]);
                assert_eq!(receipt.commit_at_utc(), document["commit_at_utc"]);
                assert_eq!(
                    serde_json::to_value(receipt.participant_aliases()).unwrap(),
                    document["participant_aliases"]
                );
                assert_eq!(
                    serde_json::to_value(receipt.consent_record_sha256()).unwrap(),
                    document["consent_record_sha256"]
                );
                assert_eq!(
                    format!("{receipt:?}"),
                    "HistoricalConsentReceipt([REDACTED])"
                );
            }
            "export" => {
                let receipt = decode_export_receipt(wire, wire.len()).unwrap();
                assert_eq!(hex(receipt.exact_sha256()), case["exact_sha256"]);
                assert_eq!(receipt.receipt_sha256(), case["operation_receipt_sha256"]);
                let document: Value = serde_json::from_slice(wire).unwrap();
                assert_eq!(receipt.purpose(), document["purpose"]);
                assert_eq!(receipt.tenant_id(), document["tenant_id"]);
                assert_eq!(receipt.site_id(), document["site_id"]);
                assert_eq!(receipt.label_sha256(), document["label_sha256"]);
                assert_eq!(receipt.evaluated_at_utc(), document["evaluated_at_utc"]);
                assert_eq!(
                    format!("{receipt:?}"),
                    "HistoricalExportReceipt([REDACTED])"
                );
            }
            _ => panic!("unknown independent fixture family"),
        }
    }
}

#[test]
fn rehashed_semantic_counterexamples_and_independent_identity_hashes_fail() {
    for case in fixture()["negative_cases"].as_array().unwrap() {
        let wire = case["wire"].as_str().unwrap().as_bytes();
        let expected = match case["expected_error"].as_str().unwrap() {
            "InvalidReceipt" => Error::InvalidReceipt,
            "ResourceLimit" => Error::ResourceLimit,
            "HashMismatch" => Error::HashMismatch,
            _ => panic!("unknown fixture error"),
        };
        assert_eq!(
            parse(case["family"].as_str().unwrap(), wire, wire.len()),
            Err(expected),
            "{}",
            case["name"]
        );
    }
}

#[test]
fn all_fields_are_required_closed_typed_and_duplicate_intolerant() {
    for case in fixture()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["name"] == "base")
    {
        let family = case["family"].as_str().unwrap();
        let wire = case["wire"].as_str().unwrap();
        let document: Value = serde_json::from_str(wire).unwrap();
        for (key, value) in document.as_object().unwrap() {
            let mut omitted = document.clone();
            omitted.as_object_mut().unwrap().remove(key);
            assert_eq!(
                parse(family, &serde_json::to_vec(&omitted).unwrap(), 1_048_576),
                Err(Error::InvalidShape),
                "missing {family}/{key}"
            );
            let duplicate = format!(
                "{{{}:{value},{}",
                serde_json::to_string(key).unwrap(),
                &wire[1..]
            );
            assert_eq!(
                parse(family, duplicate.as_bytes(), 1_048_576),
                Err(Error::InvalidShape),
                "duplicate {family}/{key}"
            );
            let mut wrong_type = document.clone();
            wrong_type[key] = Value::Null;
            assert_eq!(
                parse(family, &serde_json::to_vec(&wrong_type).unwrap(), 1_048_576),
                Err(Error::InvalidShape),
                "null {family}/{key}"
            );
        }
        for key in [
            "qualified",
            "current_consent",
            "native_pass",
            "secret",
            "capability",
        ] {
            let mut changed = document.clone();
            changed[key] = true.into();
            assert_eq!(
                parse(family, &serde_json::to_vec(&changed).unwrap(), 1_048_576),
                Err(Error::InvalidShape)
            );
        }
        for value in [Value::from(1), Value::from("true"), Value::from(0)] {
            let mut changed = document.clone();
            changed["authorized"] = value;
            assert_eq!(
                parse(family, &serde_json::to_vec(&changed).unwrap(), 1_048_576),
                Err(Error::InvalidShape)
            );
        }
        for bytes in [b"null".as_slice(), b"[]", b"true", b"{}{}", b"\xff"] {
            assert_eq!(parse(family, bytes, 1_048_576), Err(Error::InvalidShape));
        }
    }
}

#[test]
fn actual_byte_ceiling_and_caller_limit_are_inclusive_before_parsing() {
    const MAX: usize = 1_048_576;
    for case in fixture()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["name"] == "base")
    {
        let family = case["family"].as_str().unwrap();
        let wire = case["wire"].as_str().unwrap().as_bytes();
        assert_eq!(parse(family, wire, wire.len()), Ok(()));
        assert_eq!(
            parse(family, wire, wire.len() - 1),
            Err(Error::ResourceLimit)
        );
        assert_eq!(parse(family, wire, 0), Err(Error::ResourceLimit));
        assert_eq!(parse(family, wire, MAX + 1), Err(Error::ResourceLimit));
        let mut actual = wire.to_vec();
        actual.resize(MAX, b' ');
        assert_eq!(parse(family, &actual, MAX), Ok(()));
        actual.push(b' ');
        assert_eq!(parse(family, &actual, MAX), Err(Error::ResourceLimit));
        assert_eq!(parse(family, &actual, MAX + 1), Err(Error::ResourceLimit));
    }
}

#[test]
fn errors_never_echo_participant_alias_scope_or_raw_document() {
    for error in [
        Error::ResourceLimit,
        Error::InvalidShape,
        Error::InvalidReceipt,
        Error::HashMismatch,
    ] {
        let output = format!("{error} {error:?}");
        for sensitive in [
            "person-one",
            "tenant:synthetic",
            "hw:v2:",
            "zone:synthetic-room",
        ] {
            assert!(!output.contains(sensitive));
        }
    }
}
