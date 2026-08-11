use std::fmt::Write as _;

use engram_validators::contract::{
    ReasonCode, ValidatorKind, ValidatorResult, ValidatorResultError, ValidatorVerdict,
};
use engram_validators::schema::{validate_schema, SchemaInput};

use engram_core::claim::{
    Claim, ClaimError, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus,
    EmbodimentConstraints, ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer,
    ProposerVersion, RecordedTime, ScalarValue, ScopeDimensions, ScopeId, StructuredValue,
    WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};

#[test]
fn validator_kind_has_closed_stable_identity() {
    assert_eq!(
        ValidatorKind::ALL.map(|kind| (kind.as_str(), kind.version())),
        [
            ("SCHEMA", "engram.starter.schema/v0"),
            ("SIGNATURE", "engram.starter.signature/v0"),
            (
                "SOURCE_REGISTRATION",
                "engram.starter.source-registration/v0",
            ),
            ("EXPIRY", "engram.starter.expiry/v0"),
            (
                "EXACT_CONTRADICTION",
                "engram.starter.exact-contradiction/v0",
            ),
            ("SIMPLE_TEMPORAL", "engram.starter.simple-temporal/v0",),
        ]
    );
}

#[test]
fn verdicts_and_reason_codes_have_closed_stable_spellings() {
    assert_eq!(
        ValidatorVerdict::ALL.map(ValidatorVerdict::as_str),
        ["SUPPORT", "CONTRADICT", "UNKNOWN"]
    );

    let mut actual = String::new();
    for reason in ReasonCode::ALL {
        writeln!(
            actual,
            "{}|{}|{}",
            reason.validator_kind().as_str(),
            reason.verdict().as_str(),
            reason.as_str()
        )
        .unwrap();
    }
    assert_eq!(actual, include_str!("../snapshots/reason-codes-v0.snap"));
}

#[test]
fn result_is_versioned_canonical_nonempty_and_redacted() {
    let result = ValidatorResult::new(
        ValidatorKind::ExactContradiction,
        ValidatorVerdict::Unknown,
        [
            ReasonCode::ContradictionScopeMismatch,
            ReasonCode::ContradictionEdgeMismatch,
            ReasonCode::ContradictionScopeMismatch,
        ],
    )
    .unwrap();

    assert_eq!(result.contract_version(), 0);
    assert_eq!(result.validator_kind(), ValidatorKind::ExactContradiction);
    assert_eq!(
        result.validator_version(),
        "engram.starter.exact-contradiction/v0"
    );
    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        &[
            ReasonCode::ContradictionEdgeMismatch,
            ReasonCode::ContradictionScopeMismatch,
        ]
    );
    assert_eq!(
        result.canonical_snapshot(),
        concat!(
            "contract_version=0\n",
            "validator_kind=EXACT_CONTRADICTION\n",
            "validator_version=engram.starter.exact-contradiction/v0\n",
            "verdict=UNKNOWN\n",
            "reason_codes=CONTRADICTION_EDGE_MISMATCH,CONTRADICTION_SCOPE_MISMATCH\n",
        )
    );
    assert_eq!(format!("{result:?}"), "ValidatorResult([REDACTED])");

    assert_eq!(
        ValidatorResult::new(
            ValidatorKind::Schema,
            ValidatorVerdict::Support,
            std::iter::empty(),
        ),
        Err(ValidatorResultError::EmptyReasonCodes)
    );
    assert_eq!(
        ValidatorResult::new(
            ValidatorKind::Schema,
            ValidatorVerdict::Support,
            [ReasonCode::SourceSignatureValid],
        ),
        Err(ValidatorResultError::ReasonCodeValidatorMismatch)
    );
    assert_eq!(
        ValidatorResult::new(
            ValidatorKind::Schema,
            ValidatorVerdict::Support,
            [ReasonCode::ClaimSchemaRejected],
        ),
        Err(ValidatorResultError::ReasonCodeVerdictMismatch)
    );
}

#[test]
fn schema_validator_maps_typed_parse_state_without_forcing_certainty() {
    let claim = valid_claim();

    assert_result(
        &validate_schema(SchemaInput::Validated(&claim)),
        ValidatorVerdict::Support,
        ReasonCode::ClaimSchemaValid,
    );
    assert_result(
        &validate_schema(SchemaInput::Rejected(ClaimError::InvalidPredicate)),
        ValidatorVerdict::Contradict,
        ReasonCode::ClaimSchemaRejected,
    );
    assert_result(
        &validate_schema(SchemaInput::Unavailable),
        ValidatorVerdict::Unknown,
        ReasonCode::ClaimSchemaUnavailable,
    );
}

#[test]
fn schema_result_is_deterministic_and_does_not_leak_parse_details() {
    let invalid_timestamp = validate_schema(SchemaInput::Rejected(ClaimError::InvalidTimestamp));
    let invalid_predicate = validate_schema(SchemaInput::Rejected(ClaimError::InvalidPredicate));

    assert_eq!(invalid_timestamp, invalid_predicate);
    assert_eq!(
        invalid_timestamp.canonical_snapshot(),
        invalid_predicate.canonical_snapshot()
    );
}

fn assert_result(result: &ValidatorResult, verdict: ValidatorVerdict, reason: ReasonCode) {
    assert_eq!(result.validator_kind(), ValidatorKind::Schema);
    assert_eq!(result.validator_version(), "engram.starter.schema/v0");
    assert_eq!(result.verdict(), verdict);
    assert_eq!(result.reason_codes(), &[reason]);
}

fn valid_claim() -> Claim {
    let valid_from = ExactTimestamp::new(1_700_000_000, 123_456_789).unwrap();
    let valid_until = ExactTimestamp::new(1_700_000_010, 987_654_321).unwrap();
    let new_claim = NewClaim::new(
        claim_id(1),
        ClaimProposition::new(
            entity_id(2),
            Predicate::new("warehouse.cabinet_open").unwrap(),
            ScalarValue::Boolean(true),
            None,
        ),
        WorldValidInterval::new(valid_from, Some(valid_until)).unwrap(),
        ClaimProvenance::new(
            event_id(3),
            actor_id(4),
            Proposer::Service(ProposerVersion::new("schema-test/v0").unwrap()),
        ),
        ClaimScope::new(
            site_id(5),
            ScopeDimensions::new(scope_id(6), None, None, None, None, None),
            ScopeValue::new("validation").unwrap(),
            None,
            Vec::new(),
            PrivacyClass::SiteInternal,
        )
        .unwrap(),
        EmbodimentConstraints::new(Vec::new()).unwrap(),
        None,
        Probability::new(1.0).unwrap(),
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .unwrap();
    Claim::record(new_claim, RecordedTime::new(valid_from))
}

fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn entity_id(suffix: u8) -> EntityId {
    EntityId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn event_id(suffix: u8) -> EventId {
    EventId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn actor_id(suffix: u8) -> ActorId {
    ActorId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn site_id(suffix: u8) -> SiteId {
    SiteId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn scope_id(suffix: u8) -> ScopeId {
    ScopeId::from_bytes(uuid_v7(suffix)).unwrap()
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
