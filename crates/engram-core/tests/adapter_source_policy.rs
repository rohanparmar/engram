use ed25519_dalek::SigningKey;
use engram_core::event::{
    action_outcome_schema_registration, decode_and_validate, evidence_object_schema_registration,
    robot_observation_schema_registration, EventSchemaRegistration, ACTION_OUTCOME_EVENT_TYPE,
    ACTION_OUTCOME_SCHEMA_VERSION, ACTION_OUTCOME_TYPE_URL, ROBOT_OBSERVATION_EVENT_TYPE,
    ROBOT_OBSERVATION_SCHEMA_VERSION, ROBOT_OBSERVATION_TYPE_URL,
};
use engram_core::proto::{ActionOutcome, ActionOutcomeStatus, EventEnvelope, RobotObservation};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::{SourceAdmissionError, SourceAdmissionPolicySnapshot};
use prost::Message;
use prost_types::Timestamp;
use sha2::{Digest, Sha256};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));
const ADAPTER_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../config/event-source-admission/draft-m3-009-adapter-source-profile.json"
));
const TEST_SEED: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

#[test]
fn adapter_source_profile_admits_adapter_events_and_existing_evidence_for_its_bound_source() {
    let registry = registry();
    let policy = SourceAdmissionPolicySnapshot::compile(ADAPTER_POLICY.into()).unwrap();

    policy
        .evaluate(signed(&observation_event(), &registry))
        .expect("bound adapter source may record observations");
    policy
        .evaluate(signed(&outcome_event(), &registry))
        .expect("bound adapter source may record outcomes");
    policy
        .evaluate(decode_and_validate(GOLDEN_WIRE, &registry).unwrap())
        .expect("existing signed evidence remains admitted");

    let mut source_mismatch = observation_event();
    source_mismatch.source_actor_id[15] ^= 1;
    assert_eq!(
        policy
            .evaluate(signed(&source_mismatch, &registry))
            .unwrap_err(),
        SourceAdmissionError::SourceAuthenticationRejected
    );

    let mut robot_mismatch = outcome_event();
    robot_mismatch.robot_id[15] ^= 1;
    assert_eq!(
        policy
            .evaluate(signed(&robot_mismatch, &registry))
            .unwrap_err(),
        SourceAdmissionError::SourceAuthenticationRejected
    );
}

fn registry() -> [EventSchemaRegistration<'static>; 3] {
    [
        evidence_object_schema_registration(),
        action_outcome_schema_registration(),
        robot_observation_schema_registration(),
    ]
}

fn signed(
    event: &EventEnvelope,
    registry: &[EventSchemaRegistration<'static>],
) -> engram_core::event::SchemaValidatedEventEnvelope {
    let validated = decode_and_validate(&event.encode_to_vec(), registry).unwrap();
    let key = SigningKey::from_bytes(&TEST_SEED);
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap();
    let signed = sign(&validated, &SigningKeyRecord::new(&key, validity)).unwrap();
    decode_and_validate(signed.wire(), registry).unwrap()
}

fn observation_event() -> EventEnvelope {
    let value = br#"{"joint_positions":[0.1,0.2]}"#.to_vec();
    let observation = RobotObservation {
        observation_type: "joint_state".to_owned(),
        encoding: "application/json".to_owned(),
        value_sha256: Sha256::digest(&value).to_vec(),
        value,
        metadata: None,
    };
    event_with_payload(
        ROBOT_OBSERVATION_EVENT_TYPE,
        ROBOT_OBSERVATION_TYPE_URL,
        ROBOT_OBSERVATION_SCHEMA_VERSION,
        observation.encode_to_vec(),
    )
}

fn outcome_event() -> EventEnvelope {
    let outcome = ActionOutcome {
        action_outcome_id: uuid(0x21),
        action_proposal_id: uuid(0x22),
        authorization_decision_id: uuid(0x23),
        started_at: Some(Timestamp {
            seconds: 1_800_000_000,
            nanos: 100,
        }),
        ended_at: Some(Timestamp {
            seconds: 1_800_000_001,
            nanos: 200,
        }),
        status: ActionOutcomeStatus::Succeeded.into(),
        observed_effects: vec![],
        postcondition_evidence: vec![],
        failure_codes: vec![],
        human_correction: String::new(),
        robot_telemetry_ref: None,
    };
    event_with_payload(
        ACTION_OUTCOME_EVENT_TYPE,
        ACTION_OUTCOME_TYPE_URL,
        ACTION_OUTCOME_SCHEMA_VERSION,
        outcome.encode_to_vec(),
    )
}

fn event_with_payload(
    event_type: &str,
    type_url: &str,
    schema_version: &str,
    value: Vec<u8>,
) -> EventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    event_type.clone_into(&mut event.event_type);
    schema_version.clone_into(&mut event.schema_version);
    type_url.clone_into(&mut event.payload.as_mut().unwrap().type_url);
    event.payload.as_mut().unwrap().value = value;
    event.content_hash.clear();
    event.signature = None;
    event
}

fn uuid(discriminator: u8) -> Vec<u8> {
    let mut value = [0_u8; 16];
    value[0..8].copy_from_slice(&0x0198_9abc_0000_7000_u64.to_be_bytes());
    value[8..].copy_from_slice(&0x8000_0000_0000_0000_u64.to_be_bytes());
    value[15] = discriminator;
    value.to_vec()
}
