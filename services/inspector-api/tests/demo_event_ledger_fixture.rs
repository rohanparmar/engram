use base64::Engine as _;
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::proto::{EvidenceKind, EvidenceObject, PrivacyClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;

const SESSION: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/event-ledger/demo-session.jsonl"
));
const POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m1-002-source-profile.json"
));
const MCAP_SHA256: [u8; 32] = [
    0x24, 0xca, 0x1e, 0x65, 0xa0, 0x61, 0x64, 0xe3, 0xaf, 0x1b, 0x49, 0xf8, 0x6b, 0xf2, 0xad, 0x85,
    0x18, 0x88, 0x91, 0x58, 0x82, 0xa1, 0x34, 0xb3, 0xfa, 0x3c, 0x14, 0x0d, 0x39, 0x7e, 0x91, 0x87,
];

#[test]
fn demo_session_is_signed_causally_closed_and_exactly_evidence_linked() {
    let record: serde_json::Value = serde_json::from_str(SESSION.trim_end()).unwrap();
    let wire = base64::engine::general_purpose::STANDARD
        .decode(record["eventWire"].as_str().unwrap())
        .unwrap();
    let validated = decode_and_validate(&wire, &[evidence_object_schema_registration()]).unwrap();
    let policy = SourceAdmissionPolicySnapshot::compile(POLICY.into()).unwrap();
    let matched = policy.evaluate(validated).unwrap();
    let event = matched.event();

    assert_eq!(event.event_id, uuid("01989abc-0000-7000-8000-000000000001"));
    assert_eq!(event.robot_id, uuid("01989abc-0000-7000-8000-000000000005"));
    assert_eq!(
        event.robot_boot_id,
        uuid("01989abc-0000-7000-8000-000000000006")
    );
    assert_eq!(event.source_sequence, Some(9_007_199_254_740_993));
    assert!(event.causal_parent_ids.is_empty());

    let object = EvidenceObject::decode(event.payload.as_ref().unwrap().value.as_slice()).unwrap();
    assert_eq!(object.kind, EvidenceKind::Mcap as i32);
    assert_eq!(object.mime_type, "application/mcap");
    assert_eq!(object.byte_size, 857);
    assert_eq!(object.sha256, MCAP_SHA256);
    assert_eq!(object.privacy_class, PrivacyClass::SensitivePersonal as i32);

    assert_eq!(event.evidence_refs.len(), 1);
    let reference = &event.evidence_refs[0];
    assert_eq!(
        reference.evidence_id,
        uuid("01989abc-0000-7000-8000-000000000009")
    );
    assert_eq!(reference.channel_or_topic, "/camera/front/raw");
    let start = reference.start_time.as_ref().unwrap();
    assert_eq!(start.seconds, 1_700_000_000);
    assert_eq!(start.nanos, 101);
}

fn uuid(value: &str) -> Vec<u8> {
    uuid::Uuid::parse_str(value).unwrap().as_bytes().to_vec()
}
