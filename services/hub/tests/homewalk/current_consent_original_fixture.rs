//! New synthetic controller authority over unchanged producer-original history.
//! No original record, source time, authority proof or native file is rewritten.

use crate::setup;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{Duration, SecondsFormat, Utc};
use ed25519_dalek::{Signer as _, SigningKey};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

pub const ORIGINAL: &str = include_str!(
    "../../../../specs/homewalk-demo/v1/fixtures/app-source-2271d48/historical-corpus.json"
);
pub const MANIFEST: &str = include_str!(
    "../../../../specs/homewalk-demo/v1/fixtures/app-source-2271d48/session-manifest.json"
);

pub fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, byte| {
            write!(out, "{byte:02x}").unwrap();
            out
        })
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").unwrap();
        out
    })
}

pub fn source(number: u64, bytes: &[u8]) -> Value {
    json!({"event_id":format!("01989abc-0000-7000-8000-{number:012x}"),
        "evidence_id":format!("01989abc-0000-7000-8000-{:012x}",number+256),
        "bytes_base64":STANDARD.encode(bytes)})
}

pub fn bytes(source: &Value) -> Vec<u8> {
    STANDARD
        .decode(source["bytes_base64"].as_str().unwrap())
        .unwrap()
}

pub fn signed(profile: &[u8], vectors: &Value, body: &Value, signer: &str) -> (Vec<u8>, Vec<u8>) {
    let exact = serde_json::to_vec(body).unwrap();
    let mut framed = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    framed.extend(Sha256::digest(profile));
    framed.extend((exact.len() as u64).to_be_bytes());
    framed.extend(&exact);
    let seed = setup::unhex(vectors["public_test_seeds_hex"][signer].as_str().unwrap());
    let signature = SigningKey::from_bytes(&seed.try_into().unwrap()).sign(&framed);
    (exact, signature.to_bytes().to_vec())
}

pub fn fixture() -> (Vec<u8>, Value) {
    fixture_with_history(ORIGINAL, Duration::zero())
}

pub fn fixture_with_history(history: &str, activation_delay: Duration) -> (Vec<u8>, Value) {
    let mut profile: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"
    ))
    .unwrap();
    profile["contract_version"] = "engram.current-consent-authority/v4".into();
    profile["native_revision"] = "2271d4846bd3dd2ddcad544d68ef7118fefadfe2".into();
    let profile = serde_json::to_vec(&profile).unwrap();
    let vectors = fixture_for_profile(&profile, history, activation_delay);
    (profile, vectors)
}

pub fn fixture_for_profile(profile: &[u8], history: &str, activation_delay: Duration) -> Value {
    fixture_for_profile_with_lifetime(profile, history, activation_delay, Duration::hours(1))
}

pub fn fixture_for_profile_with_lifetime(
    profile: &[u8],
    history: &str,
    activation_delay: Duration,
    lifetime: Duration,
) -> Value {
    let mut vectors: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent.json"
    ))
    .unwrap();
    let mut body: Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let mut historical: Value = serde_json::from_str(history).unwrap();
    let original = historical.clone();
    let person = &original["participants"][0];
    for (target, field) in [
        ("native_tenant_id", "tenant_id"),
        ("native_site_id", "site_id"),
        ("native_session_id", "session_id"),
    ] {
        body[target] = person[field].clone();
    }
    body["contract_version"] = "engram.current-consent-enrollment/v2".into();
    body["manifest_sha256"] = sha(MANIFEST.as_bytes()).into();
    body["historical_corpus"] = source(0x46, history.as_bytes());
    body["participant_authorities"][0]["participant_id"] = person["participant_id"].clone();
    body["participant_authorities"][0]["authority_id"] = person["participant_id"].clone();
    for mapping in body["use_mappings"].as_array_mut().unwrap() {
        mapping["native_purpose"] = "REVIEW".into();
        mapping["zone_id"] = "zone:test".into();
    }
    let mut grant = original["consents"][0].clone();
    let now = Utc::now() - Duration::seconds(2) + activation_delay;
    let instant = now.to_rfc3339_opts(SecondsFormat::Millis, true);
    let expires = (now + lifetime).to_rfc3339_opts(SecondsFormat::Millis, true);
    grant["consent_id"] = "consent:engram-current-test".into();
    grant["created_at_utc"] = instant.clone().into();
    grant["effective_at_utc"] = instant.clone().into();
    grant["authority"]["asserted_at_utc"] = instant.into();
    grant["expires_at_utc"] = expires.clone().into();
    grant["retention"]["expires_at_utc"] = expires.into();
    grant["retention"]["policy_id"] = body["retention_policy_id"].clone();
    let (attestation, delegation) = proofs(profile, &body, &grant);
    body["participant_authorities"][0]["attestation"] = source(0x43, &attestation);
    body["participant_authorities"][0]["verification"] = source(0x44, &delegation);
    grant["authority"]["evidence_sha256"] = sha(&attestation).into();
    grant["authority"]["verification_receipt_sha256"] = sha(&delegation).into();
    rehash_grant(&mut grant);
    historical["consents"]
        .as_array_mut()
        .unwrap()
        .push(grant.clone());
    body["corpus"] = source(0x41, &serde_json::to_vec(&historical).unwrap());
    coverage(profile, &mut body, &grant, &attestation, &delegation);
    let (exact, signature) = signed(profile, &vectors, &body, "enrollment");
    vectors["enrollment_utf8"] = String::from_utf8(exact).unwrap().into();
    vectors["enrollment_signature_hex"] = hex(&signature).into();
    vectors["manifest_utf8"] = MANIFEST.into();
    vectors["manifest_sha256"] = sha(MANIFEST.as_bytes()).into();
    vectors["provenance"] =
        "SYNTHETIC CURRENT CONTROLLER OVER UNCHANGED ORIGINAL 2271 HISTORY; NOT REAL AUTHORITY"
            .into();
    vectors
}

pub fn grant_intent(grant: &Value) -> Value {
    let mut intent = grant.clone();
    for name in ["consent_record_sha256", "operation_receipt_sha256"] {
        intent.as_object_mut().unwrap().remove(name);
    }
    for name in ["evidence_sha256", "verification_receipt_sha256"] {
        intent["authority"].as_object_mut().unwrap().remove(name);
    }
    intent
}

fn proofs(profile: &[u8], body: &Value, grant: &Value) -> (Vec<u8>, Vec<u8>) {
    let person = &body["participant_authorities"][0];
    let attestation = serde_json::to_vec(&json!({
        "contract_version":"engram.current-consent-attestation/v2",
        "authority_profile_sha256":sha(profile), "enrollment_id":body["enrollment_id"],
        "imported_revision":body["imported_revision"], "manifest_sha256":body["manifest_sha256"],
        "historical_corpus_sha256":sha(&bytes(&body["historical_corpus"])), "controller_key":person["key"],
        "use_mappings":body["use_mappings"], "deletion_policy_sha256":body["deletion_policy_sha256"],
        "training_permission":"DENIED", "assertions":["EXPLICIT_CONSENT","EXPLICIT_REVOCATION"],
        "current_grant_intent":grant_intent(grant)
    })).unwrap();
    let mut delegation: Value = serde_json::from_slice(&bytes(&person["verification"])).unwrap();
    for field in [
        "enrollment_id",
        "native_tenant_id",
        "native_site_id",
        "native_session_id",
    ] {
        delegation[field] = body[field].clone();
    }
    for field in [
        "participant_id",
        "authority_id",
        "basis",
        "attestation_method",
    ] {
        delegation[field] = person[field].clone();
    }
    delegation["attestation_sha256"] = sha(&attestation).into();
    (attestation, serde_json::to_vec(&delegation).unwrap())
}

fn coverage(
    profile: &[u8],
    body: &mut Value,
    grant: &Value,
    attestation: &[u8],
    delegation: &[u8],
) {
    let mut coverage: Value = serde_json::from_slice(&bytes(&body["coverage"])).unwrap();
    for field in [
        "enrollment_id",
        "native_tenant_id",
        "native_site_id",
        "native_session_id",
        "imported_revision",
        "manifest_sha256",
        "use_mappings",
        "retention_policy_id",
        "deletion_policy_sha256",
    ] {
        coverage[field] = body[field].clone();
    }
    coverage["contract_version"] = "engram.current-consent-coverage/v2".into();
    coverage["coverage_protocol"] = "engram.current-consent-owner/v2".into();
    coverage["authority_profile_sha256"] = sha(profile).into();
    coverage["historical_corpus_sha256"] = sha(&bytes(&body["historical_corpus"])).into();
    coverage["baseline_corpus_sha256"] = sha(&bytes(&body["corpus"])).into();
    coverage["participant_ids"] = json!([grant["participant_id"]]);
    coverage["current_grants"] = json!([{"participant_id":grant["participant_id"],
        "consent_id":grant["consent_id"],"consent_record_sha256":grant["consent_record_sha256"],
        "attestation_sha256":sha(attestation),"delegation_sha256":sha(delegation)}]);
    body["coverage"] = source(0x42, &serde_json::to_vec(&coverage).unwrap());
}

pub fn rehash_grant(grant: &mut Value) {
    // Independent ASCII test oracle for the pinned native Python JSON preimage.
    let mut material = grant.clone();
    for field in ["consent_record_sha256", "operation_receipt_sha256"] {
        material.as_object_mut().unwrap().remove(field);
    }
    // Match Python's sorted-key preimage even when a dependency enables
    // serde_json's preserve_order feature for the shared test binary.
    material.sort_all_objects();
    let wire = serde_json::to_vec(&material).unwrap();
    assert!(wire.is_ascii());
    let hash = sha(&wire);
    let receipt = format!(
        "homewalk-explicit-consent\0v1\0{hash}\0{}",
        grant["authority"]["verification_receipt_sha256"]
            .as_str()
            .unwrap()
    );
    grant["consent_record_sha256"] = hash.into();
    grant["operation_receipt_sha256"] = sha(receipt.as_bytes()).into();
}

#[cfg(test)]
fn reverse_objects(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            let reversed = std::mem::take(fields).into_iter().rev();
            *fields = reversed.collect();
            fields.values_mut().for_each(reverse_objects);
        }
        Value::Array(values) => values.iter_mut().for_each(reverse_objects),
        _ => {}
    }
}

#[test]
fn synthetic_current_grant_hashes_ignore_object_insertion_order() {
    let (_, vectors) = fixture();
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let mut corpus: Value = serde_json::from_slice(&bytes(&body["corpus"])).unwrap();
    let grant = corpus["consents"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap();
    let expected = grant.clone();
    reverse_objects(grant);
    rehash_grant(grant);
    assert_eq!(
        grant["consent_record_sha256"],
        expected["consent_record_sha256"]
    );
    assert_eq!(
        grant["operation_receipt_sha256"],
        expected["operation_receipt_sha256"]
    );
    engram_core::homewalk_native_consent::decode_consent_corpus(
        &serde_json::to_vec(&corpus).unwrap(),
        1_048_576,
    )
    .unwrap();
    assert_eq!(bytes(&body["historical_corpus"]), ORIGINAL.as_bytes());
}

pub fn request(profile: &[u8], body: &Value) -> engram_hub::homewalk::consent::ConsentUseRequest {
    let profile: Value = serde_json::from_slice(profile).unwrap();
    engram_hub::homewalk::consent::ConsentUseRequest::new(
        Uuid::parse_str(profile["receiver_actor_id"].as_str().unwrap()).unwrap(),
        "fixture",
        body["native_session_id"].as_str().unwrap(),
        1,
        setup::unhex(body["manifest_sha256"].as_str().unwrap())
            .try_into()
            .unwrap(),
        [71; 32],
    )
    .unwrap()
}

pub fn rebind_coverage(body: &mut Value) {
    let corpus: Value = serde_json::from_slice(&bytes(&body["corpus"])).unwrap();
    let mut coverage: Value = serde_json::from_slice(&bytes(&body["coverage"])).unwrap();
    coverage["baseline_corpus_sha256"] = sha(&bytes(&body["corpus"])).into();
    coverage["historical_corpus_sha256"] = sha(&bytes(&body["historical_corpus"])).into();
    let grant = corpus["consents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["consent_id"] == "consent:engram-current-test")
        .unwrap_or(&corpus["consents"][0]);
    coverage["current_grants"][0]["consent_id"] = grant["consent_id"].clone();
    coverage["current_grants"][0]["consent_record_sha256"] = grant["consent_record_sha256"].clone();
    body["coverage"] = source(0x42, &serde_json::to_vec(&coverage).unwrap());
}

/// Rebuild the acyclic proof closure around exact, possibly malformed A bytes.
/// Native records and all canonical source signatures remain independently valid.
pub fn replace_attestation(body: &mut Value, exact: &[u8]) {
    let person = &mut body["participant_authorities"][0];
    person["attestation"] = source(0x43, exact);
    let mut delegation: Value = serde_json::from_slice(&bytes(&person["verification"])).unwrap();
    delegation["attestation_sha256"] = sha(exact).into();
    let delegation = serde_json::to_vec(&delegation).unwrap();
    person["verification"] = source(0x44, &delegation);
    let mut corpus: Value = serde_json::from_slice(&bytes(&body["corpus"])).unwrap();
    let grant = &mut corpus["consents"][1];
    grant["authority"]["evidence_sha256"] = sha(exact).into();
    grant["authority"]["verification_receipt_sha256"] = sha(&delegation).into();
    rehash_grant(grant);
    body["corpus"] = source(0x41, &serde_json::to_vec(&corpus).unwrap());
    rebind_coverage(body);
    let mut coverage: Value = serde_json::from_slice(&bytes(&body["coverage"])).unwrap();
    coverage["current_grants"][0]["attestation_sha256"] = sha(exact).into();
    coverage["current_grants"][0]["delegation_sha256"] = sha(&delegation).into();
    body["coverage"] = source(0x42, &serde_json::to_vec(&coverage).unwrap());
}

pub fn renumber(body: &mut Value, first: u64) {
    for (index, pointer) in [
        "/corpus",
        "/coverage",
        "/historical_corpus",
        "/participant_authorities/0/attestation",
        "/participant_authorities/0/verification",
    ]
    .iter()
    .enumerate()
    {
        let value = body.pointer_mut(pointer).unwrap();
        *value = source(first + u64::try_from(index).unwrap(), &bytes(value));
    }
}

pub fn vectors_for(profile: &[u8], original: &Value, body: &Value) -> Value {
    let mut vectors = original.clone();
    let (wire, signature) = signed(profile, original, body, "enrollment");
    vectors["enrollment_utf8"] = String::from_utf8(wire).unwrap().into();
    vectors["enrollment_signature_hex"] = hex(&signature).into();
    vectors
}

pub fn withdrawal(grant: &Value, vectors: &Value) -> Value {
    let update: Value = serde_json::from_str(vectors["append_utf8"].as_str().unwrap()).unwrap();
    let prior: Value = serde_json::from_slice(&bytes(&update["corpus"])).unwrap();
    let mut record = prior["revocations"][0].clone();
    for field in [
        "tenant_id",
        "site_id",
        "session_id",
        "participant_id",
        "consent_id",
        "consent_record_sha256",
    ] {
        record[field] = grant[field].clone();
    }
    let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    record["created_at_utc"] = now.clone().into();
    record["effective_at_utc"] = now.clone().into();
    record["deletion_workflow"]["requested_at_utc"] = now.clone().into();
    record["authority"] = grant["authority"].clone();
    record["authority"]["asserted_at_utc"] = now.into();
    record["authority"]["assertion_type"] = "EXPLICIT_REVOCATION".into();
    record["reason"] = "Synthetic current controller withdrawal".into();
    rehash_withdrawal(&mut record);
    record
}

#[test]
fn synthetic_withdrawal_hashes_are_accepted_by_native_decoder() {
    let (_, vectors) = fixture();
    let mut historical: Value = serde_json::from_str(ORIGINAL).unwrap();
    let record = withdrawal(&historical["consents"][0], &vectors);
    historical["revocations"]
        .as_array_mut()
        .unwrap()
        .push(record);
    engram_core::homewalk_native_consent::decode_consent_corpus(
        &serde_json::to_vec(&historical).unwrap(),
        1_048_576,
    )
    .unwrap();
    let expected = historical["revocations"][0].clone();
    let record = &mut historical["revocations"][0];
    reverse_objects(record);
    rehash_withdrawal(record);
    assert_eq!(*record, expected);
    engram_core::homewalk_native_consent::decode_consent_corpus(
        &serde_json::to_vec(&historical).unwrap(),
        1_048_576,
    )
    .unwrap();
    assert_eq!(
        sha(ORIGINAL.as_bytes()),
        "ba4358b15651c09f8b96f74b36c508b98dd3eb8f7f15e964120e68db1aaf80a9"
    );
}

pub fn rehash_withdrawal(record: &mut Value) {
    // Pinned native domain/preimage oracle, restricted to these ASCII fixtures.
    let mut event = record.clone();
    for key in ["revocation_record_sha256", "operation_receipt_sha256"] {
        event.as_object_mut().unwrap().remove(key);
    }
    for key in ["event_sha256", "new_audit_head_sha256"] {
        event["audit"].as_object_mut().unwrap().remove(key);
    }
    for key in ["deletion_request_id", "request_receipt_sha256"] {
        event["deletion_workflow"]
            .as_object_mut()
            .unwrap()
            .remove(key);
    }
    // Both native hash preimages use sorted keys even with preserve_order.
    event.sort_all_objects();
    let bytes = serde_json::to_vec(&event).unwrap();
    assert!(bytes.is_ascii());
    let mut input = b"homewalk-consent-revocation-event\0v1\0".to_vec();
    input.extend(bytes);
    let event_hash = sha(&input);
    record["audit"]["event_sha256"] = event_hash.clone().into();
    record["audit"]["new_audit_head_sha256"] = sha(format!(
        "homewalk-consent-audit-head\0v1\0{}\0{event_hash}",
        record["audit"]["prior_audit_head_sha256"].as_str().unwrap()
    )
    .as_bytes())
    .into();
    let deletion = format!(
        "deletion:sha256:{}",
        sha(format!("homewalk-consent-deletion-request\0v1\0{event_hash}").as_bytes())
    );
    record["deletion_workflow"]["deletion_request_id"] = deletion.clone().into();
    let queued = sha(format!(
        "homewalk-deletion-queue\0v1\0{deletion}\0{}",
        record["participant_id"].as_str().unwrap()
    )
    .as_bytes());
    record["deletion_workflow"]["request_receipt_sha256"] = queued.clone().into();
    let mut material = record.clone();
    for key in ["revocation_record_sha256", "operation_receipt_sha256"] {
        material.as_object_mut().unwrap().remove(key);
    }
    material.sort_all_objects();
    let hash = sha(&serde_json::to_vec(&material).unwrap());
    record["revocation_record_sha256"] = hash.clone().into();
    record["operation_receipt_sha256"] =
        sha(format!("homewalk-consent-revocation\0v1\0{hash}\0{queued}").as_bytes()).into();
}
