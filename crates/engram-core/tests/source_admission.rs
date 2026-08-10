use ed25519_dalek::SigningKey;
use engram_core::event::{
    decode_and_validate, evidence_object_schema_registration, EventSchemaRegistration,
};
use engram_core::proto::EventEnvelope;
use engram_core::signature::{sign, IntegrityError, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::{
    KeyLifecycle, SourceAdmissionError, SourceAdmissionPolicyError, SourceAdmissionPolicySnapshot,
    SOURCE_ADMISSION_PROFILE,
};
use prost::Message;
use serde_json::{json, Value};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));

#[test]
fn exact_default_deny_snapshot_admits_only_its_signed_fixture() {
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let validated =
        decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap();
    assert_eq!(
        policy.sha256(),
        &hex_32("b3f5147beb428dd0b28b8aacda6243fa63589e6401964206949c3dcf57a4aa82")
    );
    assert_eq!(policy.exact_bytes(), POLICY);
    let admitted = policy.evaluate(validated).unwrap();

    assert_eq!(admitted.original_wire(), GOLDEN_WIRE);
    assert_eq!(
        admitted.event().event_id,
        decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()])
            .unwrap()
            .event()
            .event_id
    );
    assert_eq!(admitted.schema_receipt().format_version(), 1);
    assert_eq!(admitted.integrity_receipt().format_version(), 1);
    assert_eq!(admitted.source_policy_match_receipt().format_version(), 1);
    assert_eq!(admitted.source_policy_match_receipt().policy_epoch(), 1);
    assert_eq!(
        admitted.source_policy_match_receipt().profile(),
        SOURCE_ADMISSION_PROFILE
    );
    assert_eq!(
        admitted
            .source_policy_match_receipt()
            .policy_snapshot_sha256(),
        &hex_32("b3f5147beb428dd0b28b8aacda6243fa63589e6401964206949c3dcf57a4aa82")
    );
    assert_eq!(
        admitted.source_policy_match_receipt().key_lifecycle(),
        KeyLifecycle::Active
    );

    let debug = format!("{admitted:?}");
    for secret in [
        "01989abc000070008000000000000002",
        "6c31041268f471609c79f5f2dbcc38e4",
        "d75a980182b10ab7d54bfed3c964073a",
    ] {
        assert!(!debug.contains(secret));
    }
}

#[test]
fn policy_compilation_rejects_malformed_unsupported_and_unsafe_records() {
    let mut unknown = policy_value();
    unknown["unexpected"] = json!(true);
    assert_policy_error(&unknown, SourceAdmissionPolicyError::MalformedPolicy);

    let mut profile = policy_value();
    profile["profile"] = json!("engram.event-source-admission/unknown");
    assert_policy_error(
        &profile,
        SourceAdmissionPolicyError::UnsupportedPolicyProfile,
    );

    let mut zero_epoch = policy_value();
    zero_epoch["policy_epoch"] = json!(0);
    assert_policy_error(
        &zero_epoch,
        SourceAdmissionPolicyError::UnsupportedPolicyProfile,
    );

    let mut integrity = policy_value();
    integrity["integrity_profile_sha256"] = json!("00".repeat(32));
    assert_policy_error(
        &integrity,
        SourceAdmissionPolicyError::UnsupportedIntegrityProfile,
    );

    let mut binding = policy_value();
    binding["sources"][0]["tenant_id"] = json!("01989abc000060008000000000000002");
    assert_policy_error(&binding, SourceAdmissionPolicyError::InvalidSourceBinding);

    let mut weak_key = policy_value();
    weak_key["sources"][0]["keys"][0]["public_key"] = json!("00".repeat(32));
    assert_policy_error(&weak_key, SourceAdmissionPolicyError::InvalidKeyRecord);

    let mut interval = policy_value();
    interval["sources"][0]["keys"][0]["not_after"] =
        interval["sources"][0]["keys"][0]["not_before"].clone();
    assert_policy_error(&interval, SourceAdmissionPolicyError::InvalidKeyRecord);

    let mut future_retired = policy_value();
    future_retired["sources"][0]["keys"][0]["lifecycle"] = json!("RETIRED");
    set_interval(&mut future_retired, (1_800_000_001, 0), (1_800_000_002, 0));
    assert_policy_error(
        &future_retired,
        SourceAdmissionPolicyError::InvalidKeyRecord,
    );

    let mut duplicate_source = policy_value();
    let duplicate = duplicate_source["sources"][0].clone();
    duplicate_source["sources"]
        .as_array_mut()
        .unwrap()
        .push(duplicate);
    assert_policy_error(
        &duplicate_source,
        SourceAdmissionPolicyError::DuplicateOrAmbiguousSource,
    );

    let mut duplicate_key = policy_value();
    let mut second_source = duplicate_key["sources"][0].clone();
    second_source["source_actor_id"] = json!("01989abc000070008000000000000006");
    duplicate_key["sources"]
        .as_array_mut()
        .unwrap()
        .push(second_source);
    assert_policy_error(
        &duplicate_key,
        SourceAdmissionPolicyError::DuplicateOrAmbiguousKey,
    );

    let mut unknown_compromise_time = policy_value();
    unknown_compromise_time["sources"][0]["keys"][0]["compromised_at"] =
        json!({"seconds": 1_785_853_800_i64, "nanos": 0});
    assert_policy_error(
        &unknown_compromise_time,
        SourceAdmissionPolicyError::MalformedPolicy,
    );

    assert_eq!(
        SourceAdmissionPolicySnapshot::compile(vec![b' '; 1_048_577].into()).unwrap_err(),
        SourceAdmissionPolicyError::PolicyTooLarge
    );
}

#[test]
fn exact_scope_capability_and_source_key_are_default_deny() {
    for field in ["tenant_id", "site_id", "source_actor_id", "robot_id"] {
        let mut value = policy_value();
        value["sources"][0][field] = json!("01989abc000070008000000000000006");
        assert_eq!(
            compile(&value)
                .evaluate(validated(GOLDEN_WIRE))
                .unwrap_err(),
            SourceAdmissionError::SourceNotRegistered,
            "scope field {field}"
        );
    }

    let mut capability = policy_value();
    capability["sources"][0]["allowed_event_types"] = json!(["engram.evidence.image.secondary"]);
    assert_eq!(
        compile(&capability)
            .evaluate(validated(GOLDEN_WIRE))
            .unwrap_err(),
        SourceAdmissionError::SourceCapabilityDenied
    );

    let mut key = policy_value();
    key["sources"][0]["keys"][0]["public_key"] = json!(hex(&SigningKey::from_bytes(&[0x42; 32])
        .verifying_key()
        .to_bytes()));
    assert_eq!(
        compile(&key).evaluate(validated(GOLDEN_WIRE)).unwrap_err(),
        SourceAdmissionError::KeyNotRegisteredForSource
    );

    let unicode_event_type = "\u{00a0}engram.evidence.image.observed\u{2003}";
    let mut unicode_capability = policy_value();
    unicode_capability["sources"][0]["allowed_event_types"] = json!([unicode_event_type]);
    compile(&unicode_capability)
        .evaluate(signed_event_with_type(unicode_event_type))
        .unwrap();

    let literal_asterisk = "*";
    let mut literal_capability = policy_value();
    literal_capability["sources"][0]["allowed_event_types"] = json!([literal_asterisk]);
    compile(&literal_capability)
        .evaluate(signed_event_with_type(literal_asterisk))
        .unwrap();
}

#[test]
fn unsigned_invalid_revoked_and_compromised_events_never_fall_back() {
    let policy = compile(&policy_value());
    let mut unsigned = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    unsigned.content_hash.clear();
    unsigned.signature = None;
    assert_eq!(
        policy
            .evaluate(validated(&unsigned.encode_to_vec()))
            .unwrap_err(),
        SourceAdmissionError::SignatureRequired
    );

    let mut invalid = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    invalid.signature.as_mut().unwrap().value[0] ^= 1;
    assert_eq!(
        policy
            .evaluate(validated(&invalid.encode_to_vec()))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::InvalidSignature)
    );

    let mut denied_capability = policy_value();
    denied_capability["sources"][0]["allowed_event_types"] =
        json!(["engram.evidence.image.secondary"]);
    assert_eq!(
        compile(&denied_capability)
            .evaluate(validated(&invalid.encode_to_vec()))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::InvalidSignature)
    );

    let mut revoked = policy_value();
    revoked["sources"][0]["keys"][0]["lifecycle"] = json!("REVOKED");
    assert_eq!(
        compile(&revoked)
            .evaluate(validated(&invalid.encode_to_vec()))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::InvalidSignature)
    );
    assert_eq!(
        compile(&revoked)
            .evaluate(validated(GOLDEN_WIRE))
            .unwrap_err(),
        SourceAdmissionError::KeyRevoked
    );

    let mut compromised = policy_value();
    compromised["sources"][0]["keys"][0]["lifecycle"] = json!("COMPROMISED");
    assert_eq!(
        compile(&compromised)
            .evaluate(validated(GOLDEN_WIRE))
            .unwrap_err(),
        SourceAdmissionError::KeyCompromised
    );
}

#[test]
fn validity_boundaries_and_retired_history_are_exact() {
    let start = (1_785_853_802_i64, 223_456_789_u32);
    let end = (start.0, start.1 + 2);

    let mut active = policy_value();
    set_interval(&mut active, start, end);
    let active = compile(&active);
    assert_eq!(
        active
            .evaluate(signed_event_at(start.0, start.1 - 1))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::KeyOutsideValidity)
    );
    assert_eq!(
        active
            .evaluate(signed_event_at(start.0, start.1))
            .unwrap()
            .source_policy_match_receipt()
            .key_lifecycle(),
        KeyLifecycle::Active
    );
    active.evaluate(signed_event_at(end.0, end.1 - 1)).unwrap();
    assert_eq!(
        active.evaluate(signed_event_at(end.0, end.1)).unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::KeyOutsideValidity)
    );

    let mut retired = policy_value();
    set_interval(&mut retired, start, end);
    retired["sources"][0]["keys"][0]["lifecycle"] = json!("RETIRED");
    let retired = compile(&retired);
    assert_eq!(
        retired
            .evaluate(signed_event_at(start.0, start.1))
            .unwrap()
            .source_policy_match_receipt()
            .key_lifecycle(),
        KeyLifecycle::Retired
    );
    let out_of_window = signed_event_at(end.0, end.1);
    let mut forged = EventEnvelope::decode(out_of_window.original_wire()).unwrap();
    forged.signature.as_mut().unwrap().value[0] ^= 1;
    assert_eq!(
        retired
            .evaluate(validated(&forged.encode_to_vec()))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::InvalidSignature)
    );
    assert_eq!(
        retired.evaluate(signed_event_at(end.0, end.1)).unwrap_err(),
        SourceAdmissionError::KeyRetiredOutsideHistoricalWindow
    );
}

#[test]
fn rotation_allows_gaps_but_rejects_overlap() {
    let second_key = json!({
        "public_key": "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
        "not_before": {"seconds": 1_800_000_000_i64, "nanos": 0},
        "not_after": {"seconds": 2_000_000_000_i64, "nanos": 0},
        "lifecycle": "ACTIVE"
    });

    let mut overlap = policy_value();
    overlap["sources"][0]["keys"]
        .as_array_mut()
        .unwrap()
        .push(second_key.clone());
    assert_policy_error(
        &overlap,
        SourceAdmissionPolicyError::InvalidRotationSchedule,
    );

    let mut gap = policy_value();
    let mut after_gap = second_key;
    after_gap["not_before"] = json!({"seconds": 1_900_000_001_i64, "nanos": 0});
    gap["sources"][0]["keys"]
        .as_array_mut()
        .unwrap()
        .push(after_gap);
    compile(&gap);
}

#[test]
fn source_rotation_selects_each_registered_signing_key() {
    let start = (1_785_853_802_i64, 223_456_789_u32);
    let boundary = (start.0, start.1 + 2);
    let end = (start.0, start.1 + 4);
    let second_seed = hex_32("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb");

    let mut policy = policy_value();
    set_interval(&mut policy, start, boundary);
    policy["sources"][0]["keys"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "public_key": "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "not_before": {"seconds": boundary.0, "nanos": boundary.1},
            "not_after": {"seconds": end.0, "nanos": end.1},
            "lifecycle": "ACTIVE"
        }));
    let policy = compile(&policy);

    policy
        .evaluate(signed_event_at(start.0, boundary.1 - 1))
        .unwrap();
    policy
        .evaluate(signed_event_at_with_key(
            boundary.0,
            boundary.1,
            &second_seed,
        ))
        .unwrap();
    assert_eq!(
        policy
            .evaluate(signed_event_at(boundary.0, boundary.1))
            .unwrap_err(),
        SourceAdmissionError::IntegrityRejected(IntegrityError::KeyOutsideValidity)
    );
}

#[test]
fn immutable_snapshots_preserve_historical_receipts_after_revocation() {
    let active = compile(&policy_value());
    let admitted = active.evaluate(validated(GOLDEN_WIRE)).unwrap();
    let admitted_wire = admitted.original_wire().to_vec();
    let active_sha = *admitted
        .source_policy_match_receipt()
        .policy_snapshot_sha256();

    let mut revoked = policy_value();
    revoked["sources"][0]["keys"][0]["lifecycle"] = json!("REVOKED");
    let revoked = compile(&revoked);
    assert_ne!(revoked.sha256(), &active_sha);
    assert_eq!(
        revoked.evaluate(validated(GOLDEN_WIRE)).unwrap_err(),
        SourceAdmissionError::KeyRevoked
    );

    assert_eq!(admitted.original_wire(), admitted_wire);
    assert_eq!(
        admitted
            .source_policy_match_receipt()
            .policy_snapshot_sha256(),
        &active_sha
    );
}

fn validated(wire: &[u8]) -> engram_core::event::SchemaValidatedEventEnvelope {
    decode_and_validate(wire, &[evidence_object_schema_registration()]).unwrap()
}

fn signed_event_at(seconds: i64, nanos: u32) -> engram_core::event::SchemaValidatedEventEnvelope {
    signed_event_at_with_key(
        seconds,
        nanos,
        &hex_32("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"),
    )
}

fn signed_event_at_with_key(
    seconds: i64,
    nanos: u32,
    seed: &[u8; 32],
) -> engram_core::event::SchemaValidatedEventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event.content_hash.clear();
    event.signature = None;
    let recorded_at = event.recorded_at.as_mut().unwrap();
    recorded_at.seconds = seconds;
    recorded_at.nanos = i32::try_from(nanos).unwrap();
    let unsigned = validated(&event.encode_to_vec());
    let signing_key = SigningKey::from_bytes(seed);
    let validity = KeyValidity::new(1_600_000_000, 0, 2_000_000_000, 0).unwrap();
    let signed = sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity)).unwrap();
    validated(signed.wire())
}

fn signed_event_with_type(event_type: &str) -> engram_core::event::SchemaValidatedEventEnvelope {
    let registration = EventSchemaRegistration {
        event_type,
        ..evidence_object_schema_registration()
    };
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event_type.clone_into(&mut event.event_type);
    event.content_hash.clear();
    event.signature = None;
    let unsigned = decode_and_validate(&event.encode_to_vec(), &[registration]).unwrap();
    let signing_key = SigningKey::from_bytes(&hex_32(
        "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
    ));
    let validity = KeyValidity::new(1_600_000_000, 0, 2_000_000_000, 0).unwrap();
    let signed = sign(&unsigned, &SigningKeyRecord::new(&signing_key, validity)).unwrap();
    decode_and_validate(signed.wire(), &[registration]).unwrap()
}

fn policy_value() -> Value {
    serde_json::from_slice(POLICY).unwrap()
}

fn compile(value: &Value) -> SourceAdmissionPolicySnapshot {
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(value).unwrap().into()).unwrap()
}

fn assert_policy_error(value: &Value, expected: SourceAdmissionPolicyError) {
    assert_eq!(
        SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(value).unwrap().into())
            .unwrap_err(),
        expected
    );
}

fn set_interval(value: &mut Value, start: (i64, u32), end: (i64, u32)) {
    value["sources"][0]["keys"][0]["not_before"] = json!({"seconds": start.0, "nanos": start.1});
    value["sources"][0]["keys"][0]["not_after"] = json!({"seconds": end.0, "nanos": end.1});
}

fn hex(value: &[u8]) -> String {
    let mut output = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(&mut output, "{byte:02x}").unwrap();
    }
    output
}

fn hex_32(value: &str) -> [u8; 32] {
    let bytes = value.as_bytes();
    std::array::from_fn(|index| {
        let pair = &bytes[index * 2..index * 2 + 2];
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()
    })
}
use std::fmt::Write as _;
