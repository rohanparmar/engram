use ed25519_dalek::VerifyingKey;
use engram_core::claim::{
    Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, RecordedTime,
    ScalarValue, ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::event::{decode_and_validate, evidence_object_schema_registration};
use engram_core::signature::{
    verify, IntegrityError, IntegrityVerifiedEventEnvelope, KeyValidity, VerificationKeyRecord,
};
use engram_core::source_admission::{
    SourceAdmissionError, SourceAdmissionPolicySnapshot, SourcePolicyMatchedEventEnvelope,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorVerdict};
use engram_validators::integrity::{validate_source_registration, validate_source_signature};

const GOLDEN_WIRE: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tests/fixtures/golden_event.pb"
));
const SOURCE_POLICY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../config/event-source-admission/draft-m1-002-source-profile.json"
));
const GOLDEN_PUBLIC_KEY: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];

#[test]
fn unavailable_signature_is_a_valid_unknown_result() {
    let result = validate_source_signature(&claim(event_id(4)), None);

    assert_eq!(result.validator_kind(), ValidatorKind::Signature);
    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourceSignatureUnavailable]
    );
    assert_eq!(
        result.canonical_snapshot(),
        "contract_version=0\n\
         validator_kind=SIGNATURE\n\
         validator_version=engram.starter.signature/v0\n\
         verdict=UNKNOWN\n\
         reason_codes=SOURCE_SIGNATURE_UNAVAILABLE\n"
    );
}

#[test]
fn rejected_signature_fails_closed_without_error_or_identity_disclosure() {
    let result = validate_source_signature(
        &claim(event_id(4)),
        Some(Err(IntegrityError::InvalidSignature)),
    );

    assert_eq!(result.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourceSignatureRejected]
    );
    assert_eq!(format!("{result:?}"), "ValidatorResult([REDACTED])");
    assert!(!result.canonical_snapshot().contains("InvalidSignature"));
}

#[test]
fn exact_verified_source_event_supports_its_claim_signature() {
    let verified = integrity_verified();
    let source_event_id =
        EventId::from_bytes(verified.event().event_id.as_slice().try_into().unwrap()).unwrap();
    let result = validate_source_signature(&claim(source_event_id), Some(Ok(&verified)));

    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(result.reason_codes(), &[ReasonCode::SourceSignatureValid]);
}

#[test]
fn verified_signature_for_another_event_fails_closed() {
    let verified = integrity_verified();
    let result = validate_source_signature(&claim(event_id(254)), Some(Ok(&verified)));

    assert_eq!(result.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(result.reason_codes(), &[ReasonCode::SourceEventMismatch]);
    assert_eq!(format!("{result:?}"), "ValidatorResult([REDACTED])");
}

#[test]
fn unavailable_source_registration_is_a_valid_unknown_result() {
    let result = validate_source_registration(&claim(event_id(4)), None);

    assert_eq!(result.validator_kind(), ValidatorKind::SourceRegistration);
    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourceRegistrationUnavailable]
    );
}

#[test]
fn rejected_source_registration_fails_closed_without_error_disclosure() {
    let result = validate_source_registration(
        &claim(event_id(4)),
        Some(Err(SourceAdmissionError::SourceAuthenticationRejected)),
    );

    assert_eq!(result.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourceRegistrationRejected]
    );
    assert!(!result
        .canonical_snapshot()
        .contains("SourceAuthenticationRejected"));
}

#[test]
fn exact_source_policy_match_supports_only_a_local_candidate() {
    let matched = source_policy_match();
    let source_event_id =
        EventId::from_bytes(matched.event().event_id.as_slice().try_into().unwrap()).unwrap();
    let result = validate_source_registration(&claim(source_event_id), Some(Ok(&matched)));

    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourcePolicyMatchedLocalCandidate]
    );
    assert_eq!(
        result.canonical_snapshot(),
        "contract_version=0\n\
         validator_kind=SOURCE_REGISTRATION\n\
         validator_version=engram.starter.source-registration/v0\n\
         verdict=SUPPORT\n\
         reason_codes=SOURCE_POLICY_MATCHED_LOCAL_CANDIDATE\n"
    );
}

#[test]
fn source_policy_receipt_for_another_event_fails_closed() {
    let matched = source_policy_match();
    let result = validate_source_registration(&claim(event_id(254)), Some(Ok(&matched)));

    assert_eq!(result.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(
        result.reason_codes(),
        &[ReasonCode::SourceRegistrationEventMismatch]
    );
    assert_eq!(format!("{result:?}"), "ValidatorResult([REDACTED])");
}

#[test]
fn fixed_integrity_inputs_are_deterministic() {
    let verified = integrity_verified();
    let matched = source_policy_match();
    let claim = claim(
        EventId::from_bytes(verified.event().event_id.as_slice().try_into().unwrap()).unwrap(),
    );

    assert_eq!(
        validate_source_signature(&claim, Some(Ok(&verified))),
        validate_source_signature(&claim, Some(Ok(&verified)))
    );
    assert_eq!(
        validate_source_registration(&claim, Some(Ok(&matched))),
        validate_source_registration(&claim, Some(Ok(&matched)))
    );
}

fn claim(source_event_id: EventId) -> Claim {
    let timestamp = ExactTimestamp::new(1_700_000_000, 123_456_789).unwrap();
    let append_content = NewClaim::new(
        ClaimId::from_bytes(uuid_v7(1)).unwrap(),
        ClaimProposition::new(
            EntityId::from_bytes(uuid_v7(2)).unwrap(),
            Predicate::new("warehouse.bin_occupied").unwrap(),
            ScalarValue::Boolean(true),
            None,
        ),
        WorldValidInterval::new(timestamp, None).unwrap(),
        ClaimProvenance::new(
            source_event_id,
            ActorId::from_bytes(uuid_v7(5)).unwrap(),
            Proposer::Service(ProposerVersion::new("validator-fixture/v1").unwrap()),
        ),
        ClaimScope::new(
            SiteId::from_bytes(uuid_v7(3)).unwrap(),
            ScopeDimensions::new(
                ScopeId::from_bytes(uuid_v7(6)).unwrap(),
                None,
                None,
                None,
                None,
                None,
            ),
            ScopeValue::new("validator-test").unwrap(),
            None,
            Vec::new(),
            PrivacyClass::SiteInternal,
        )
        .unwrap(),
        EmbodimentConstraints::new(Vec::new()).unwrap(),
        None,
        Probability::new(0.5).unwrap(),
        ClaimStatus::Raw,
        StructuredValue::empty(),
    )
    .unwrap();
    Claim::record(append_content, RecordedTime::new(timestamp))
}

fn event_id(suffix: u8) -> EventId {
    EventId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn source_policy_match() -> SourcePolicyMatchedEventEnvelope {
    let policy = SourceAdmissionPolicySnapshot::compile(SOURCE_POLICY.into()).unwrap();
    let event = decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap();
    policy.evaluate(event).unwrap()
}

fn integrity_verified() -> IntegrityVerifiedEventEnvelope {
    let public_key = VerifyingKey::from_bytes(&GOLDEN_PUBLIC_KEY).unwrap();
    let validity = KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap();
    let event = decode_and_validate(GOLDEN_WIRE, &[evidence_object_schema_registration()]).unwrap();
    verify(event, &VerificationKeyRecord::new(&public_key, validity)).unwrap()
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
