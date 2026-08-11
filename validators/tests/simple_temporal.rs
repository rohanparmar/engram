use std::collections::BTreeMap;

use engram_core::{
    claim::{
        Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
        ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, RecordedTime,
        ScalarValue, ScopeDimensions, ScopeId, StructuredValue, Unit, WorldValidInterval,
    },
    claim_edge::{
        ClaimRelation, ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope, NewClaimRelation,
    },
    entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId},
};
use engram_validators::{
    contract::{ReasonCode, ValidatorKind, ValidatorVerdict},
    simple_temporal::{validate_exact_contradiction, validate_expiry, validate_simple_temporal},
};
use prost_types::{value::Kind, Struct, Value};

#[test]
fn expiry_supports_claim_at_its_exact_inclusive_start() {
    let claim = claim(1, 7, timestamp(100, 123), Some(timestamp(200, 456)));

    let result = validate_expiry(&claim, timestamp(100, 123));

    assert_eq!(result.validator_kind(), ValidatorKind::Expiry);
    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(result.reason_codes(), [ReasonCode::ClaimCurrent]);
}

#[test]
fn expiry_returns_unknown_one_nanosecond_before_start() {
    let claim = claim(1, 7, timestamp(100, 123), Some(timestamp(200, 456)));

    let result = validate_expiry(&claim, timestamp(100, 122));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(result.reason_codes(), [ReasonCode::ClaimNotYetValid]);
}

#[test]
fn expiry_treats_exact_world_valid_end_as_exclusive() {
    let claim = claim(1, 7, timestamp(100, 123), Some(timestamp(200, 456)));

    let at_end = validate_expiry(&claim, timestamp(200, 456));
    let after_end = validate_expiry(&claim, timestamp(200, 457));

    for result in [at_end, after_end] {
        assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
        assert_eq!(result.reason_codes(), [ReasonCode::ClaimExpired]);
    }
}

#[test]
fn expiry_keeps_unbounded_claim_current_at_a_later_exact_time() {
    let claim = claim(1, 7, timestamp(100, 123), None);

    let result = validate_expiry(&claim, timestamp(253_402_300_799, 999_999_999));

    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(result.reason_codes(), [ReasonCode::ClaimCurrent]);
}

#[test]
fn exact_contradiction_returns_typed_unknown_when_input_is_unavailable() {
    let result = validate_exact_contradiction(None, None, None);

    assert_eq!(result.validator_kind(), ValidatorKind::ExactContradiction);
    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionInputUnavailable]
    );
}

#[test]
fn exact_contradiction_requires_an_explicit_contradicts_edge_with_exact_endpoints() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let second = claim(2, 8, timestamp(150, 0), Some(timestamp(250, 0)));
    let wrong_kind = relation(
        ClaimRelationKind::Supports,
        first.claim_id(),
        second.claim_id(),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&wrong_kind));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionEdgeMismatch]
    );
}

#[test]
fn exact_contradiction_rejects_a_contradicts_edge_with_different_endpoints() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let second = claim(2, 8, timestamp(150, 0), Some(timestamp(250, 0)));
    let wrong_endpoint = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        claim_id(3),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&wrong_endpoint));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionEdgeMismatch]
    );
}

#[test]
fn exact_contradiction_returns_unknown_for_different_exact_scopes() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let second = claim_in_scope(2, 8, timestamp(150, 0), Some(timestamp(250, 0)), 5);
    let edge = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&edge));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionScopeMismatch]
    );
}

#[test]
fn exact_contradiction_requires_edge_scope_to_match_both_claims() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let second = claim(2, 8, timestamp(150, 0), Some(timestamp(250, 0)));
    let wrong_scope = relation_in_scope(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
        5,
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&wrong_scope));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionScopeMismatch]
    );
}

#[test]
fn exact_contradiction_requires_different_exact_values() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let same_value = claim(2, 7, timestamp(150, 0), Some(timestamp(250, 0)));
    let edge = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        same_value.claim_id(),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&same_value), Some(&edge));

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionPropositionMismatch]
    );
}

#[test]
fn exact_contradiction_requires_same_subject_predicate_and_unit() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 0)));
    let mismatches = [
        claim_with_proposition(
            2,
            3,
            "warehouse.bin_inventory_count",
            8,
            Some("count"),
            timestamp(150, 0),
            Some(timestamp(250, 0)),
            4,
        ),
        claim_with_proposition(
            3,
            2,
            "warehouse.bin_inventory_weight",
            8,
            Some("count"),
            timestamp(150, 0),
            Some(timestamp(250, 0)),
            4,
        ),
        claim_with_proposition(
            4,
            2,
            "warehouse.bin_inventory_count",
            8,
            Some("items"),
            timestamp(150, 0),
            Some(timestamp(250, 0)),
            4,
        ),
    ];

    for mismatch in mismatches {
        let edge = relation(
            ClaimRelationKind::Contradicts,
            first.claim_id(),
            mismatch.claim_id(),
        );
        let result = validate_exact_contradiction(Some(&first), Some(&mismatch), Some(&edge));
        assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
        assert_eq!(
            result.reason_codes(),
            [ReasonCode::ContradictionPropositionMismatch]
        );
    }
}

#[test]
fn exact_contradiction_treats_touching_half_open_intervals_as_disjoint() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 123)));
    let second = claim(2, 8, timestamp(200, 123), Some(timestamp(300, 0)));
    let edge = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&edge));

    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::ContradictionValidTimeDisjoint]
    );
}

#[test]
fn exact_contradiction_contradicts_only_on_exact_overlapping_propositions() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 124)));
    let second = claim(2, 8, timestamp(200, 123), Some(timestamp(300, 0)));
    let edge = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
    );

    let result = validate_exact_contradiction(Some(&first), Some(&second), Some(&edge));

    assert_eq!(result.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(result.reason_codes(), [ReasonCode::ExplicitContradiction]);
}

#[test]
fn exact_contradiction_is_deterministic_when_claim_order_is_swapped() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(250, 0)));
    let second = claim(2, 8, timestamp(150, 0), Some(timestamp(300, 0)));
    let edge = relation(
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
    );

    assert_eq!(
        validate_exact_contradiction(Some(&first), Some(&second), Some(&edge)),
        validate_exact_contradiction(Some(&second), Some(&first), Some(&edge))
    );
}

#[test]
fn simple_temporal_supports_exact_proposition_match_during_overlap() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 124)));
    let second = claim(2, 7, timestamp(200, 123), Some(timestamp(300, 0)));

    let result = validate_simple_temporal(&first, &second);

    assert_eq!(result.validator_kind(), ValidatorKind::SimpleTemporal);
    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(result.reason_codes(), [ReasonCode::ExactPropositionMatch]);
}

#[test]
fn simple_temporal_treats_touching_half_open_intervals_as_compatible() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 123)));
    let second = claim(2, 8, timestamp(200, 123), Some(timestamp(300, 0)));

    let result = validate_simple_temporal(&first, &second);

    assert_eq!(result.verdict(), ValidatorVerdict::Support);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::TemporallyDisjointCompatible]
    );
}

#[test]
fn simple_temporal_keeps_overlapping_different_values_unknown_without_cardinality() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(200, 124)));
    let second = claim(2, 8, timestamp(200, 123), Some(timestamp(300, 0)));

    let result = validate_simple_temporal(&first, &second);

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::TemporalOverlapUnresolved]
    );
}

#[test]
fn simple_temporal_keeps_overlapping_different_scope_unknown() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(250, 0)));
    let second = claim_in_scope(2, 7, timestamp(150, 0), Some(timestamp(300, 0)), 5);

    let result = validate_simple_temporal(&first, &second);

    assert_eq!(result.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        result.reason_codes(),
        [ReasonCode::TemporalOverlapUnresolved]
    );
}

#[test]
fn exact_value_comparison_retains_structured_json_signed_zero() {
    let negative_zero = claim_with_scalar_value(
        1,
        2,
        "warehouse.bin_inventory_ratio",
        json_number(-0.0),
        None,
        timestamp(100, 0),
        Some(timestamp(200, 0)),
        4,
    );
    let positive_zero = claim_with_scalar_value(
        2,
        2,
        "warehouse.bin_inventory_ratio",
        json_number(0.0),
        None,
        timestamp(150, 0),
        Some(timestamp(250, 0)),
        4,
    );
    let edge = relation(
        ClaimRelationKind::Contradicts,
        negative_zero.claim_id(),
        positive_zero.claim_id(),
    );

    let contradiction =
        validate_exact_contradiction(Some(&negative_zero), Some(&positive_zero), Some(&edge));
    let temporal = validate_simple_temporal(&negative_zero, &positive_zero);

    assert_eq!(contradiction.verdict(), ValidatorVerdict::Contradict);
    assert_eq!(
        contradiction.reason_codes(),
        [ReasonCode::ExplicitContradiction]
    );
    assert_eq!(temporal.verdict(), ValidatorVerdict::Unknown);
    assert_eq!(
        temporal.reason_codes(),
        [ReasonCode::TemporalOverlapUnresolved]
    );
}

#[test]
fn simple_temporal_is_deterministic_when_claim_order_is_swapped() {
    let first = claim(1, 7, timestamp(100, 0), Some(timestamp(250, 0)));
    let second = claim(2, 8, timestamp(150, 0), Some(timestamp(300, 0)));

    assert_eq!(
        validate_simple_temporal(&first, &second),
        validate_simple_temporal(&second, &first)
    );
}

#[test]
fn simple_temporal_does_not_reject_earlier_starting_replacement_claims() {
    let replacement = claim(1, 7, timestamp(100, 0), Some(timestamp(250, 0)));
    let replaced = claim(2, 7, timestamp(150, 0), Some(timestamp(300, 0)));

    for kind in [ClaimRelationKind::Corrects, ClaimRelationKind::Supersedes] {
        let edge = relation(kind, replacement.claim_id(), replaced.claim_id());
        assert_eq!(edge.kind(), kind);
        assert_eq!(
            validate_simple_temporal(&replacement, &replaced).verdict(),
            ValidatorVerdict::Support
        );
    }
}

fn claim(id_suffix: u8, value: i64, start: ExactTimestamp, end: Option<ExactTimestamp>) -> Claim {
    claim_in_scope(id_suffix, value, start, end, 4)
}

fn claim_in_scope(
    id_suffix: u8,
    value: i64,
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    scope_suffix: u8,
) -> Claim {
    claim_with_proposition(
        id_suffix,
        2,
        "warehouse.bin_inventory_count",
        value,
        Some("count"),
        start,
        end,
        scope_suffix,
    )
}

#[allow(clippy::too_many_arguments)]
fn claim_with_proposition(
    id_suffix: u8,
    subject_suffix: u8,
    predicate: &str,
    value: i64,
    unit: Option<&str>,
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    scope_suffix: u8,
) -> Claim {
    claim_with_scalar_value(
        id_suffix,
        subject_suffix,
        predicate,
        ScalarValue::Integer(value),
        unit,
        start,
        end,
        scope_suffix,
    )
}

#[allow(clippy::too_many_arguments)]
fn claim_with_scalar_value(
    id_suffix: u8,
    subject_suffix: u8,
    predicate: &str,
    value: ScalarValue,
    unit: Option<&str>,
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    scope_suffix: u8,
) -> Claim {
    let append_content = NewClaim::new(
        claim_id(id_suffix),
        ClaimProposition::new(
            entity_id(subject_suffix),
            Predicate::new(predicate).unwrap(),
            value,
            unit.map(|value| Unit::new(value).unwrap()),
        ),
        WorldValidInterval::new(start, end).unwrap(),
        ClaimProvenance::new(
            event_id(id_suffix),
            actor_id(3),
            Proposer::Service(ProposerVersion::new("starter-validator-test/v0").unwrap()),
        ),
        scope(scope_suffix),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(0.5).unwrap(),
        ClaimStatus::Proposed,
        StructuredValue::empty(),
    )
    .unwrap();
    Claim::record(
        append_content,
        RecordedTime::new(timestamp(300, u32::from(id_suffix))),
    )
}

fn json_number(number: f64) -> ScalarValue {
    ScalarValue::Json(
        StructuredValue::new(Struct {
            fields: BTreeMap::from([(
                "number".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(number)),
                },
            )]),
        })
        .unwrap(),
    )
}

fn scope(suffix: u8) -> ClaimScope {
    ClaimScope::new(
        site_id(suffix),
        ScopeDimensions::new(scope_id(suffix), None, None, None, None, None),
        token("inventory-audit"),
        None,
        vec![],
        PrivacyClass::SiteInternal,
    )
    .unwrap()
}

fn relation(kind: ClaimRelationKind, source: ClaimId, target: ClaimId) -> ClaimRelation {
    relation_in_scope(kind, source, target, 4)
}

fn relation_in_scope(
    kind: ClaimRelationKind,
    source: ClaimId,
    target: ClaimId,
    scope_suffix: u8,
) -> ClaimRelation {
    let append_content = NewClaimRelation::new(
        edge_id(9),
        source,
        target,
        kind,
        EdgeProvenance::new(
            ClaimProvenance::new(
                event_id(9),
                actor_id(9),
                Proposer::Service(ProposerVersion::new("starter-validator-test/v0").unwrap()),
            ),
            None,
        ),
        EdgeScope::new(
            scope_id(scope_suffix),
            site_id(scope_suffix),
            token("inventory-audit"),
        ),
        StructuredValue::empty(),
    )
    .unwrap();
    ClaimRelation::record(append_content, RecordedTime::new(timestamp(301, 0)))
}

fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
    ExactTimestamp::new(seconds, nanos).unwrap()
}

fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn edge_id(suffix: u8) -> EdgeId {
    EdgeId::from_bytes(uuid_v7(suffix)).unwrap()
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

fn scope_id(suffix: u8) -> ScopeId {
    ScopeId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn site_id(suffix: u8) -> SiteId {
    SiteId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn token(value: &str) -> ScopeValue {
    ScopeValue::new(value).unwrap()
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
