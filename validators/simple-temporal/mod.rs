//! Exact deterministic expiry, contradiction, and simple temporal validators.

use engram_core::claim::{Claim, ExactTimestamp, WorldValidInterval};
use engram_core::claim_edge::{ClaimRelation, ClaimRelationKind};

use crate::contract::{ReasonCode, ValidatorResult};

/// Evaluates one Claim at an explicit exact world time.
#[must_use]
pub fn validate_expiry(claim: &Claim, evaluated_at: ExactTimestamp) -> ValidatorResult {
    if evaluated_at < claim.valid_time().start() {
        ValidatorResult::single(ReasonCode::ClaimNotYetValid)
    } else if claim
        .valid_time()
        .end()
        .is_some_and(|end| evaluated_at >= end)
    {
        ValidatorResult::single(ReasonCode::ClaimExpired)
    } else {
        ValidatorResult::single(ReasonCode::ClaimCurrent)
    }
}

/// Evaluates an explicit contradiction edge against its exact Claim endpoints.
#[must_use]
pub fn validate_exact_contradiction(
    first: Option<&Claim>,
    second: Option<&Claim>,
    relation: Option<&ClaimRelation>,
) -> ValidatorResult {
    let (Some(first), Some(second), Some(relation)) = (first, second, relation) else {
        return ValidatorResult::single(ReasonCode::ContradictionInputUnavailable);
    };
    let endpoints_match = (relation.source_claim_id() == first.claim_id()
        && relation.target_claim_id() == second.claim_id())
        || (relation.source_claim_id() == second.claim_id()
            && relation.target_claim_id() == first.claim_id());
    if relation.kind() != ClaimRelationKind::Contradicts || !endpoints_match {
        return ValidatorResult::single(ReasonCode::ContradictionEdgeMismatch);
    }
    let claim_scope = first.scope();
    let relation_scope = relation.scope();
    if claim_scope != second.scope()
        || relation_scope.tenant_id() != claim_scope.tenant_id()
        || relation_scope.site_id() != claim_scope.site_id()
        || relation_scope.purpose() != claim_scope.purpose()
    {
        return ValidatorResult::single(ReasonCode::ContradictionScopeMismatch);
    }
    let first_proposition = first.proposition();
    let second_proposition = second.proposition();
    if first_proposition.subject() != second_proposition.subject()
        || first_proposition.predicate() != second_proposition.predicate()
        || first_proposition.unit() != second_proposition.unit()
        || exact_values_equal(first, second)
    {
        return ValidatorResult::single(ReasonCode::ContradictionPropositionMismatch);
    }
    if !intervals_overlap(first.valid_time(), second.valid_time()) {
        return ValidatorResult::single(ReasonCode::ContradictionValidTimeDisjoint);
    }

    ValidatorResult::single(ReasonCode::ExplicitContradiction)
}

/// Compares two immutable Claims without assuming unaccepted cardinality semantics.
#[must_use]
pub fn validate_simple_temporal(first: &Claim, second: &Claim) -> ValidatorResult {
    if !intervals_overlap(first.valid_time(), second.valid_time()) {
        ValidatorResult::single(ReasonCode::TemporallyDisjointCompatible)
    } else if first.scope() == second.scope()
        && proposition_axes_match(first, second)
        && exact_values_equal(first, second)
    {
        ValidatorResult::single(ReasonCode::ExactPropositionMatch)
    } else {
        ValidatorResult::single(ReasonCode::TemporalOverlapUnresolved)
    }
}

fn proposition_axes_match(left: &Claim, right: &Claim) -> bool {
    let left = left.proposition();
    let right = right.proposition();
    left.subject() == right.subject()
        && left.predicate() == right.predicate()
        && left.unit() == right.unit()
}

fn exact_values_equal(left: &Claim, right: &Claim) -> bool {
    left.proposition().value().draft_protobuf_bytes()
        == right.proposition().value().draft_protobuf_bytes()
}

fn intervals_overlap(left: WorldValidInterval, right: WorldValidInterval) -> bool {
    right.end().is_none_or(|end| left.start() < end)
        && left.end().is_none_or(|end| right.start() < end)
}
