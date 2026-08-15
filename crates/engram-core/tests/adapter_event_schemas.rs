use engram_core::event::{
    action_outcome_schema_registration, decode_and_validate, evidence_object_schema_registration,
    robot_observation_schema_registration, EventSchemaRegistration, EventValidationError,
    PayloadValidationError, ACTION_OUTCOME_EVENT_TYPE, ACTION_OUTCOME_SCHEMA_VERSION,
    ACTION_OUTCOME_TYPE_URL, ROBOT_OBSERVATION_EVENT_TYPE, ROBOT_OBSERVATION_SCHEMA_VERSION,
    ROBOT_OBSERVATION_TYPE_URL,
};
use engram_core::proto::{
    ActionOutcome, ActionOutcomeStatus, EventEnvelope, ObservedPhysicalEffect, RiskGroup,
    RobotObservation, ScalarValue,
};
use prost::Message;
use prost_types::Timestamp;
use sha2::{Digest, Sha256};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));

#[test]
fn canonical_action_outcome_registration_accepts_a_valid_payload_additively() {
    let event = outcome_event(&valid_outcome());
    let registry = [
        evidence_object_schema_registration(),
        action_outcome_schema_registration(),
    ];

    decode_and_validate(GOLDEN_WIRE, &registry).expect("existing EvidenceObject remains valid");
    let admitted = decode_and_validate(&event.encode_to_vec(), &registry)
        .expect("canonical ActionOutcome is registered and valid");

    assert_eq!(admitted.event().event_type, ACTION_OUTCOME_EVENT_TYPE);
    assert_eq!(
        admitted.event().schema_version,
        ACTION_OUTCOME_SCHEMA_VERSION
    );
    assert_eq!(
        admitted.event().payload.as_ref().unwrap().type_url,
        ACTION_OUTCOME_TYPE_URL
    );
}

#[test]
fn canonical_robot_observation_registration_accepts_a_hash_bound_payload_additively() {
    let event = observation_event(&valid_observation());
    let registry = [
        evidence_object_schema_registration(),
        action_outcome_schema_registration(),
        robot_observation_schema_registration(),
    ];

    decode_and_validate(GOLDEN_WIRE, &registry).expect("existing EvidenceObject remains valid");
    decode_and_validate(&outcome_event(&valid_outcome()).encode_to_vec(), &registry)
        .expect("existing ActionOutcome remains valid");
    let admitted = decode_and_validate(&event.encode_to_vec(), &registry)
        .expect("canonical RobotObservation is registered and valid");

    assert_eq!(admitted.event().event_type, ROBOT_OBSERVATION_EVENT_TYPE);
}

#[test]
fn robot_observation_validator_rejects_unbound_or_unbounded_values() {
    let registry = registry();
    let mut digest_mismatch = valid_observation();
    digest_mismatch.value_sha256[0] ^= 1;
    assert_schema_violation(
        &observation_event(&digest_mismatch),
        &registry,
        "observation_value_sha256_mismatch",
    );

    let mut non_ascii = valid_observation();
    non_ascii.observation_type = "joint_stäte".to_owned();
    assert_schema_violation(
        &observation_event(&non_ascii),
        &registry,
        "invalid_observation_type",
    );

    let mut oversized = valid_observation();
    oversized.value = vec![0x42; 65_537];
    oversized.value_sha256 = Sha256::digest(&oversized.value).to_vec();
    assert_schema_violation(
        &observation_event(&oversized),
        &registry,
        "invalid_observation_value",
    );
}

#[test]
fn action_outcome_validator_rejects_missing_lineage_and_invalid_terminal_timing() {
    let registry = registry();
    let mut missing_lineage = valid_outcome();
    missing_lineage.action_proposal_id.clear();
    assert_schema_violation(
        &outcome_event(&missing_lineage),
        &registry,
        "required_uuid_v7_lineage",
    );

    let mut missing_end = valid_outcome();
    missing_end.ended_at = None;
    assert_schema_violation(
        &outcome_event(&missing_end),
        &registry,
        "terminal_outcome_end_required",
    );

    let mut reversed = valid_outcome();
    reversed.ended_at.as_mut().unwrap().seconds = 1_799_999_999;
    assert_schema_violation(
        &outcome_event(&reversed),
        &registry,
        "terminal_outcome_end_required",
    );

    let mut empty_scalar = valid_outcome();
    empty_scalar.observed_effects.push(ObservedPhysicalEffect {
        effect_type: "joint_position".to_owned(),
        resource_id: uuid(0x24),
        observed_value: Some(ScalarValue { value: None }),
        risk_group: RiskGroup::Low.into(),
        context: None,
    });
    assert_schema_violation(
        &outcome_event(&empty_scalar),
        &registry,
        "invalid_observed_effect",
    );
}

fn registry() -> [EventSchemaRegistration<'static>; 3] {
    [
        evidence_object_schema_registration(),
        action_outcome_schema_registration(),
        robot_observation_schema_registration(),
    ]
}

fn assert_schema_violation(
    event: &EventEnvelope,
    registry: &[EventSchemaRegistration<'static>],
    expected: &'static str,
) {
    let error = decode_and_validate(&event.encode_to_vec(), registry).unwrap_err();
    assert!(matches!(
        error,
        EventValidationError::InvalidPayload {
            source: PayloadValidationError::SchemaViolation(actual),
            ..
        } if actual == expected
    ));
}

fn observation_event(observation: &RobotObservation) -> EventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    ROBOT_OBSERVATION_EVENT_TYPE.clone_into(&mut event.event_type);
    ROBOT_OBSERVATION_SCHEMA_VERSION.clone_into(&mut event.schema_version);
    ROBOT_OBSERVATION_TYPE_URL.clone_into(&mut event.payload.as_mut().unwrap().type_url);
    event.payload.as_mut().unwrap().value = observation.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    event
}

fn valid_observation() -> RobotObservation {
    let value = br#"{"joint_positions":[0.1,0.2]}"#.to_vec();
    RobotObservation {
        observation_type: "joint_state".to_owned(),
        encoding: "application/json".to_owned(),
        value_sha256: Sha256::digest(&value).to_vec(),
        value,
        metadata: None,
    }
}

fn outcome_event(outcome: &ActionOutcome) -> EventEnvelope {
    let mut event = EventEnvelope::decode(GOLDEN_WIRE).unwrap();
    ACTION_OUTCOME_EVENT_TYPE.clone_into(&mut event.event_type);
    ACTION_OUTCOME_SCHEMA_VERSION.clone_into(&mut event.schema_version);
    ACTION_OUTCOME_TYPE_URL.clone_into(&mut event.payload.as_mut().unwrap().type_url);
    event.payload.as_mut().unwrap().value = outcome.encode_to_vec();
    event.content_hash.clear();
    event.signature = None;
    event
}

fn valid_outcome() -> ActionOutcome {
    ActionOutcome {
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
    }
}

fn uuid(discriminator: u8) -> Vec<u8> {
    let mut value = [0_u8; 16];
    value[0..8].copy_from_slice(&0x0198_9abc_0000_7000_u64.to_be_bytes());
    value[8..].copy_from_slice(&0x8000_0000_0000_0000_u64.to_be_bytes());
    value[15] = discriminator;
    value.to_vec()
}
