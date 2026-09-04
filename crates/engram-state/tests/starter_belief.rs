use std::collections::BTreeMap;

use engram_core::{
    claim::{
        Claim, ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
        ExactDuration, ExactTimestamp, FiniteFloat, NewClaim, Predicate, PrivacyClass, Proposer,
        ProposerVersion, RecordedTime, ScalarBytes, ScalarText, ScalarValue, ScopeDimensions,
        ScopeId, StructuredValue, WorldValidInterval,
    },
    claim_edge::{
        ClaimEvidenceRelation, ClaimRelation, ClaimRelationKind, EdgeId, EdgeProvenance, EdgeScope,
        EventEvidenceReferenceKey, EvidenceRelationKind, NewClaimEvidenceRelation,
        NewClaimRelation,
    },
    entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId},
};
use engram_state::{
    belief::{
        starter_adjudicator_artifact_receipt, starter_projection_artifact_receipt,
        ExactBeliefValue, StarterBeliefStatus, STARTER_ADJUDICATOR_ARTIFACT_DESCRIPTOR,
        STARTER_ADJUDICATOR_ARTIFACT_SHA256, STARTER_PROJECTION_ARTIFACT_DESCRIPTOR,
        STARTER_PROJECTION_ARTIFACT_SHA256,
    },
    starter::{
        project_beliefs, project_owned_by, BoundValidatorResult, StarterProfile,
        StarterProjectionError, StarterProjectionRequest, StarterProjectionTarget,
        ValidationTarget,
    },
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use prost_types::{value::Kind, Struct, Value};

const OWNERSHIP_GOLDEN: [u8; 32] = [
    0x11, 0xd7, 0xab, 0xd5, 0xb0, 0x88, 0x92, 0xee, 0xe6, 0x24, 0x14, 0x38, 0x02, 0xd8, 0x16, 0xf0,
    0x50, 0x9a, 0x6b, 0x06, 0x61, 0x24, 0xa2, 0xa4, 0xdd, 0x66, 0x17, 0x63, 0xf7, 0x7f, 0x36, 0x8b,
];

#[test]
fn golden_alice_to_bob_has_current_history_and_complete_lineage() {
    let evaluated_at = timestamp(250, 987_654_321);
    let subject = entity_id(10);
    let alice = entity_id(11);
    let bob = entity_id(12);
    let alice_claim = ownership_claim(
        1,
        subject,
        alice,
        timestamp(100, 1),
        Some(timestamp(200, 2)),
        0.6,
    );
    let bob_claim = ownership_claim(2, subject, bob, timestamp(200, 2), None, 0.8);
    let correction = relation(
        21,
        ClaimRelationKind::Corrects,
        bob_claim.claim_id(),
        alice_claim.claim_id(),
        4,
    );
    let alice_evidence = evidence(31, alice_claim.claim_id(), 41, 0, 4);
    let bob_evidence = evidence(32, bob_claim.claim_id(), 42, 1, 4);
    let validations = supported_validations(&[&alice_claim, &bob_claim], evaluated_at);
    let request = request(
        subject,
        evaluated_at,
        vec![bob_claim.clone(), alice_claim.clone()],
        vec![correction],
        vec![bob_evidence, alice_evidence],
        validations,
        4,
    );
    assert_eq!(
        format!("{request:?}"),
        "StarterProjectionRequest([REDACTED])"
    );

    let projection = project_owned_by(&request).unwrap();
    assert_eq!(projection.projection_hash().into_bytes(), OWNERSHIP_GOLDEN);
    assert_eq!(format!("{projection:?}"), "StarterProjection([REDACTED])");
    assert_eq!(
        format!("{:?}", projection.current()),
        "StarterBeliefSnapshot([REDACTED])"
    );
    assert_eq!(
        format!("{:?}", projection.current().lineage()),
        "BeliefLineage([REDACTED])"
    );

    assert_eq!(
        projection.current().status(),
        StarterBeliefStatus::Provisional
    );
    assert_eq!(
        projection.current().selected(),
        Some(&ExactBeliefValue::new(ScalarValue::Entity(bob)))
    );
    assert_eq!(projection.current().valid_time().start(), timestamp(200, 2));
    assert_eq!(projection.history().len(), 1);
    assert_eq!(
        projection.history()[0].selected(),
        Some(&ExactBeliefValue::new(ScalarValue::Entity(alice)))
    );
    assert_eq!(
        projection.history()[0].valid_time().end(),
        Some(timestamp(200, 2))
    );
    assert_eq!(projection.current().lineage().claim_relations().len(), 1);
    assert_eq!(projection.current().lineage().evidence_relations().len(), 1);
    assert_eq!(
        projection.history()[0].lineage().evidence_relations().len(),
        1
    );
    assert_eq!(
        projection.projection_hash(),
        engram_core::claim::Sha256Digest::digest(projection.canonical_v1_bytes())
    );
    assert!(projection
        .canonical_v1_bytes()
        .windows(STARTER_PROJECTION_ARTIFACT_SHA256.len())
        .any(|window| window == STARTER_PROJECTION_ARTIFACT_SHA256));
    assert!(projection
        .canonical_v1_bytes()
        .windows(STARTER_ADJUDICATOR_ARTIFACT_SHA256.len())
        .any(|window| window == STARTER_ADJUDICATOR_ARTIFACT_SHA256));
    assert_ne!(projection.input_hash(), projection.projection_hash());
    assert_eq!(
        projection.target().key_hash(),
        engram_core::claim::Sha256Digest::digest(&projection.target().canonical_key_bytes())
    );
    let later_target = StarterProjectionTarget::new(
        subject,
        Predicate::new("owned_by").unwrap(),
        scope(4),
        StarterProfile::OwnedByV1,
        timestamp(251, 0),
    );
    assert_eq!(projection.target().key_hash(), later_target.key_hash());
    assert_ne!(
        projection.target().evaluation_target_hash(),
        later_target.evaluation_target_hash()
    );
}

#[test]
fn permutations_and_exact_duplicates_are_idempotent() {
    let evaluated_at = timestamp(250, 9);
    let subject = entity_id(10);
    let alice_claim = ownership_claim(
        1,
        subject,
        entity_id(11),
        timestamp(100, 1),
        Some(timestamp(200, 2)),
        0.6,
    );
    let bob_claim = ownership_claim(2, subject, entity_id(12), timestamp(200, 2), None, 0.8);
    let correction = relation(
        21,
        ClaimRelationKind::Corrects,
        bob_claim.claim_id(),
        alice_claim.claim_id(),
        4,
    );
    let alice_evidence = evidence(31, alice_claim.claim_id(), 41, 0, 4);
    let validations = supported_validations(&[&alice_claim, &bob_claim], evaluated_at);
    let canonical = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![alice_claim.clone(), bob_claim.clone()],
        vec![correction.clone()],
        vec![alice_evidence.clone()],
        validations.clone(),
        4,
    ))
    .unwrap();

    for seed in 1..=64 {
        let mut claims = vec![alice_claim.clone(), bob_claim.clone()];
        let mut relations = vec![correction.clone()];
        let mut evidence_relations = vec![alice_evidence.clone()];
        let mut shuffled_validations = validations.clone();
        deterministic_shuffle(&mut claims, seed);
        deterministic_shuffle(&mut relations, seed.wrapping_mul(3));
        deterministic_shuffle(&mut evidence_relations, seed.wrapping_mul(5));
        deterministic_shuffle(&mut shuffled_validations, seed.wrapping_mul(7));
        if seed % 2 == 0 {
            claims.extend([alice_claim.clone(), bob_claim.clone()]);
            relations.push(correction.clone());
            evidence_relations.push(alice_evidence.clone());
            shuffled_validations.extend(validations.clone());
        }

        let replay = project_owned_by(&request(
            subject,
            evaluated_at,
            claims,
            relations,
            evidence_relations,
            shuffled_validations,
            4,
        ))
        .unwrap();

        assert_eq!(canonical, replay, "seed {seed}");
        assert_eq!(
            canonical.canonical_input_v1_bytes(),
            replay.canonical_input_v1_bytes(),
            "input seed {seed}"
        );
        assert_eq!(
            canonical.canonical_v1_bytes(),
            replay.canonical_v1_bytes(),
            "seed {seed}"
        );
    }
}

#[test]
fn edge_id_cannot_identify_both_a_claim_relation_and_evidence_relation() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let first = ownership_claim(1, subject, entity_id(11), timestamp(100, 0), None, 0.7);
    let second = ownership_claim(2, subject, entity_id(12), timestamp(150, 0), None, 0.8);
    let shared_edge_id = 21;
    let invalid = request(
        subject,
        evaluated_at,
        vec![first.clone(), second.clone()],
        vec![relation(
            shared_edge_id,
            ClaimRelationKind::Contradicts,
            first.claim_id(),
            second.claim_id(),
            4,
        )],
        vec![evidence(shared_edge_id, first.claim_id(), 41, 0, 4)],
        supported_validations(&[&first, &second], evaluated_at),
        4,
    );

    assert_eq!(
        project_owned_by(&invalid),
        Err(StarterProjectionError::ConflictingEdgeIdentity)
    );
}

#[test]
fn claim_input_must_be_nonempty_but_need_not_contribute_current_lineage() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    assert_eq!(
        project_owned_by(&request(
            subject,
            evaluated_at,
            vec![],
            vec![],
            vec![],
            vec![],
            4,
        )),
        Err(StarterProjectionError::EmptyClaimInput)
    );

    for claim in [
        ownership_claim(1, subject, entity_id(11), timestamp(300, 0), None, 0.7),
        ownership_claim(
            2,
            subject,
            entity_id(12),
            timestamp(100, 0),
            Some(timestamp(200, 0)),
            0.8,
        ),
    ] {
        let projection = project_owned_by(&request(
            subject,
            evaluated_at,
            vec![claim.clone()],
            vec![],
            vec![],
            supported_validations(&[&claim], evaluated_at),
            4,
        ))
        .unwrap();
        let lineage = projection.current().lineage();

        assert_eq!(projection.current().status(), StarterBeliefStatus::Unknown);
        assert!(lineage.supporting_claim_ids().is_empty());
        assert!(lineage.contradicting_claim_ids().is_empty());
        assert!(lineage.unresolved_claim_ids().is_empty());
        assert!(lineage.claim_relations().is_empty());
        assert!(lineage.evidence_relations().is_empty());
        assert!(lineage.validations().is_empty());
    }
}

#[test]
fn canonical_input_archives_future_claims_and_unconsumed_validator_bindings() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let current = ownership_claim(
        1,
        subject,
        entity_id(11),
        timestamp(100, 0),
        Some(timestamp(275, 0)),
        0.7,
    );
    let future = ownership_claim(2, subject, entity_id(12), timestamp(300, 0), None, 0.8);

    let current_only = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![current.clone()],
        vec![],
        vec![],
        supported_validations(&[&current], evaluated_at),
        4,
    ))
    .unwrap();
    let archived_future = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![current.clone(), future.clone()],
        vec![],
        vec![],
        supported_validations(&[&current, &future], evaluated_at),
        4,
    ))
    .unwrap();

    assert_eq!(
        archived_future.input_hash(),
        engram_core::claim::Sha256Digest::digest(archived_future.canonical_input_v1_bytes())
    );
    assert_eq!(current_only.current(), archived_future.current());
    assert_eq!(current_only.history(), archived_future.history());
    assert_ne!(
        current_only.canonical_input_v1_bytes(),
        archived_future.canonical_input_v1_bytes()
    );
    assert_ne!(current_only.input_hash(), archived_future.input_hash());

    let mut changed_validations = supported_validations(&[&current, &future], evaluated_at);
    let future_schema = changed_validations
        .iter()
        .position(|bound| {
            bound.target() == ValidationTarget::claim(future.claim_id())
                && bound.result().validator_kind() == ValidatorKind::Schema
        })
        .unwrap();
    changed_validations[future_schema] = bound(
        future.claim_id(),
        evaluated_at,
        ValidatorKind::Schema,
        ValidatorVerdict::Unknown,
        ReasonCode::ClaimSchemaUnavailable,
    );
    let changed_future_binding = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![current, future],
        vec![],
        vec![],
        changed_validations,
        4,
    ))
    .unwrap();

    assert_eq!(archived_future.current(), changed_future_binding.current());
    assert_eq!(archived_future.history(), changed_future_binding.history());
    assert_ne!(
        archived_future.canonical_input_v1_bytes(),
        changed_future_binding.canonical_input_v1_bytes()
    );
    assert_ne!(
        archived_future.input_hash(),
        changed_future_binding.input_hash()
    );
}

#[test]
fn exact_nanosecond_boundaries_and_unknown_expiry_fail_closed() {
    let subject = entity_id(10);
    let evaluated_at = timestamp(200, 1);
    let claim = ownership_claim(1, subject, entity_id(11), timestamp(200, 1), None, 0.7);
    let mut validations = base_validations(claim.claim_id(), evaluated_at);
    validations.push(bound(
        claim.claim_id(),
        evaluated_at,
        ValidatorKind::Expiry,
        ValidatorVerdict::Unknown,
        ReasonCode::ClaimNotYetValid,
    ));

    let projection = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![claim.clone()],
        vec![],
        vec![],
        validations,
        4,
    ))
    .unwrap();
    assert_eq!(projection.current().status(), StarterBeliefStatus::Unknown);
    assert_eq!(projection.current().valid_time().start(), evaluated_at);
    assert_eq!(
        projection.current().lineage().unresolved_claim_ids(),
        [claim.claim_id()]
    );

    let wrong_time = timestamp(200, 0);
    let invalid = request(
        subject,
        evaluated_at,
        vec![claim.clone()],
        vec![],
        vec![],
        base_validations(claim.claim_id(), wrong_time),
        4,
    );
    assert_eq!(
        project_owned_by(&invalid),
        Err(StarterProjectionError::ValidationTimeMismatch)
    );
}

#[test]
fn unknown_pair_validation_never_promotes_an_otherwise_matching_value() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let owner = entity_id(11);
    let first = ownership_claim(1, subject, owner, timestamp(100, 0), None, 0.7);
    let second = ownership_claim(2, subject, owner, timestamp(150, 0), None, 0.8);
    let mut validations = supported_validations(&[&first, &second], evaluated_at);
    validations.push(BoundValidatorResult::new(
        ValidationTarget::claim_pair(first.claim_id(), second.claim_id(), None).unwrap(),
        evaluated_at,
        ValidatorResult::new(
            ValidatorKind::SimpleTemporal,
            ValidatorVerdict::Unknown,
            [ReasonCode::TemporalOverlapUnresolved],
        )
        .unwrap(),
    ));

    let projection = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![first.clone(), second.clone()],
        vec![],
        vec![],
        validations,
        4,
    ))
    .unwrap();

    assert_eq!(projection.current().status(), StarterBeliefStatus::Unknown);
    assert_eq!(projection.current().selected(), None);
    assert_eq!(
        projection.current().lineage().unresolved_claim_ids(),
        [first.claim_id(), second.claim_id()]
    );
}

#[test]
fn exact_contradiction_validation_is_bound_to_the_canonical_pair_and_edge() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let first = ownership_claim(1, subject, entity_id(11), timestamp(100, 0), None, 0.7);
    let second = ownership_claim(2, subject, entity_id(12), timestamp(150, 0), None, 0.8);
    let contradiction = relation(
        21,
        ClaimRelationKind::Contradicts,
        first.claim_id(),
        second.claim_id(),
        4,
    );
    let pair = ValidationTarget::claim_pair(
        second.claim_id(),
        first.claim_id(),
        Some(contradiction.edge_id()),
    )
    .unwrap();
    assert_eq!(
        pair.claim_pair_ids(),
        Some((first.claim_id(), second.claim_id()))
    );
    assert_eq!(
        pair.sha256(),
        engram_core::claim::Sha256Digest::digest(&pair.canonical_bytes())
    );
    let mut validations = supported_validations(&[&first, &second], evaluated_at);
    validations.push(BoundValidatorResult::new(
        pair,
        evaluated_at,
        ValidatorResult::new(
            ValidatorKind::ExactContradiction,
            ValidatorVerdict::Contradict,
            [ReasonCode::ExplicitContradiction],
        )
        .unwrap(),
    ));
    let projection = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![first.clone(), second.clone()],
        vec![contradiction.clone()],
        vec![],
        validations.clone(),
        4,
    ))
    .unwrap();
    assert_eq!(projection.current().status(), StarterBeliefStatus::Disputed);
    assert_eq!(projection.current().alternatives().len(), 2);

    validations.pop();
    validations.push(BoundValidatorResult::new(
        ValidationTarget::claim_pair(first.claim_id(), second.claim_id(), Some(edge_id(22)))
            .unwrap(),
        evaluated_at,
        ValidatorResult::new(
            ValidatorKind::ExactContradiction,
            ValidatorVerdict::Contradict,
            [ReasonCode::ExplicitContradiction],
        )
        .unwrap(),
    ));
    let invalid = request(
        subject,
        evaluated_at,
        vec![first, second],
        vec![contradiction],
        vec![],
        validations,
        4,
    );
    assert_eq!(
        project_owned_by(&invalid),
        Err(StarterProjectionError::ValidationRelationMismatch)
    );
}

#[test]
fn terminal_claim_statuses_fail_closed_before_supporting_validators() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    for (suffix, status, contradicted) in [
        (1, ClaimStatus::Rejected, true),
        (2, ClaimStatus::Superseded, true),
        (3, ClaimStatus::Stale, false),
        (4, ClaimStatus::Redacted, false),
    ] {
        let claim = ownership_claim_with_status(
            suffix,
            subject,
            entity_id(11),
            timestamp(100, 0),
            None,
            0.9,
            status,
        );
        let projection = project_owned_by(&request(
            subject,
            evaluated_at,
            vec![claim.clone()],
            vec![],
            vec![],
            supported_validations(&[&claim], evaluated_at),
            4,
        ))
        .unwrap();

        assert_eq!(projection.current().status(), StarterBeliefStatus::Unknown);
        assert_eq!(projection.current().selected(), None);
        if contradicted {
            assert_eq!(
                projection.current().lineage().contradicting_claim_ids(),
                [claim.claim_id()]
            );
        } else {
            assert_eq!(
                projection.current().lineage().unresolved_claim_ids(),
                [claim.claim_id()]
            );
        }
    }
}

#[test]
fn target_and_scope_mismatches_fail_closed_without_identifier_debug() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let claim = ownership_claim(1, subject, entity_id(11), timestamp(100, 0), None, 0.7);
    let invalid = request(
        subject,
        evaluated_at,
        vec![claim.clone()],
        vec![],
        vec![],
        supported_validations(&[&claim], evaluated_at),
        5,
    );

    let error = project_owned_by(&invalid).unwrap_err();
    assert_eq!(error, StarterProjectionError::ClaimTargetMismatch);
    assert_eq!(format!("{error:?}"), "StarterProjectionError([REDACTED])");
    assert_eq!(
        error.to_string(),
        "starter belief projection input is invalid"
    );
    assert_eq!(
        format!(
            "{:?}",
            project_owned_by(&request(
                subject,
                evaluated_at,
                vec![claim.clone()],
                vec![],
                vec![],
                supported_validations(&[&claim], evaluated_at),
                4,
            ))
            .unwrap()
        ),
        "StarterProjection([REDACTED])"
    );
}

#[test]
fn earlier_starting_correction_masks_only_overlap_and_target_revives() {
    let evaluated_at = timestamp(250, 0);
    let subject = entity_id(10);
    let alice = entity_id(11);
    let bob = entity_id(12);
    let target = ownership_claim(
        1,
        subject,
        alice,
        timestamp(150, 0),
        Some(timestamp(300, 0)),
        0.6,
    );
    let correction = ownership_claim(
        2,
        subject,
        bob,
        timestamp(100, 0),
        Some(timestamp(200, 0)),
        0.8,
    );
    let edge = relation(
        21,
        ClaimRelationKind::Corrects,
        correction.claim_id(),
        target.claim_id(),
        4,
    );
    let projection = project_owned_by(&request(
        subject,
        evaluated_at,
        vec![target.clone(), correction.clone()],
        vec![edge],
        vec![],
        supported_validations(&[&target, &correction], evaluated_at),
        4,
    ))
    .unwrap();

    assert_eq!(
        projection.current().selected(),
        Some(&ExactBeliefValue::new(ScalarValue::Entity(alice)))
    );
    assert_eq!(projection.current().valid_time().start(), timestamp(200, 0));
    assert_eq!(projection.history().len(), 2);
    assert_eq!(
        projection.history()[1].selected(),
        Some(&ExactBeliefValue::new(ScalarValue::Entity(bob)))
    );
    assert_eq!(
        projection.history()[1].valid_time().start(),
        timestamp(150, 0)
    );
    assert_eq!(
        projection.history()[1].valid_time().end(),
        Some(timestamp(200, 0))
    );
}

#[test]
fn exact_values_preserve_typed_arms_and_signed_zero() {
    let positive_zero = ExactBeliefValue::new(ScalarValue::Float(FiniteFloat::new(0.0).unwrap()));
    let negative_zero = ExactBeliefValue::new(ScalarValue::Float(FiniteFloat::new(-0.0).unwrap()));
    assert_ne!(positive_zero, negative_zero);
    assert_ne!(
        ExactBeliefValue::new(ScalarValue::Integer(0)),
        positive_zero
    );

    let json_positive = ExactBeliefValue::new(json_number(0.0));
    let json_negative = ExactBeliefValue::new(json_number(-0.0));
    assert_ne!(json_positive, json_negative);

    let values = [
        ScalarValue::String(ScalarText::new("zero").unwrap()),
        ScalarValue::Boolean(false),
        ScalarValue::Timestamp(timestamp(0, 1)),
        ScalarValue::Duration(ExactDuration::new(0, 1).unwrap()),
        ScalarValue::Bytes(ScalarBytes::new(vec![0]).unwrap()),
        ScalarValue::Entity(entity_id(9)),
    ];
    for value in values {
        let exact = ExactBeliefValue::new(value.clone());
        assert_eq!(exact.canonical_bytes(), value.draft_protobuf_bytes());
        assert_eq!(exact.sha256(), value.sha256());
    }
}

#[test]
fn artifact_receipts_hash_exact_semantic_descriptors() {
    assert_eq!(
        engram_core::claim::Sha256Digest::digest(STARTER_PROJECTION_ARTIFACT_DESCRIPTOR)
            .into_bytes(),
        STARTER_PROJECTION_ARTIFACT_SHA256,
    );
    assert_eq!(
        engram_core::claim::Sha256Digest::digest(STARTER_ADJUDICATOR_ARTIFACT_DESCRIPTOR)
            .into_bytes(),
        STARTER_ADJUDICATOR_ARTIFACT_SHA256,
    );
    assert_eq!(
        starter_projection_artifact_receipt()
            .content_hash()
            .into_bytes(),
        STARTER_PROJECTION_ARTIFACT_SHA256,
    );
    assert_eq!(
        starter_adjudicator_artifact_receipt()
            .content_hash()
            .into_bytes(),
        STARTER_ADJUDICATOR_ARTIFACT_SHA256,
    );
}

#[test]
fn world_relations_are_distinct_closed_profiles_with_exact_evidence() {
    let mut keys = std::collections::BTreeSet::new();
    for profile in [
        StarterProfile::NormalLocationV1,
        StarterProfile::ObservedAtV1,
        StarterProfile::InsideV1,
        StarterProfile::OnV1,
        StarterProfile::InRoomV1,
    ] {
        let input = world_request(profile, ScalarValue::Entity(entity_id(12)), None, 150);
        let projection = project_beliefs(&input).unwrap();
        assert_eq!(
            projection.current().status(),
            StarterBeliefStatus::Provisional
        );
        assert_eq!(projection.current().lineage().evidence_relations().len(), 1);
        assert_ne!(
            projection.current().adjudicator_version(),
            engram_state::belief::OWNED_BY_STARTER_ADJUDICATOR_VERSION
        );
        assert!(keys.insert(projection.target().key_hash().into_bytes()));
        assert!(project_owned_by(&input).is_err());
        assert_eq!(StarterProfile::from_name(profile.as_str()), Some(profile));
        assert!(project_beliefs(&world_request(
            profile,
            ScalarValue::Boolean(true),
            None,
            150
        ))
        .is_err());
        let missing = StarterProjectionRequest::new(
            input.target().clone(),
            input.claims().to_vec(),
            vec![],
            vec![],
            input.validator_results().to_vec(),
        );
        assert_eq!(
            project_beliefs(&missing),
            Err(StarterProjectionError::ClaimEvidenceMissing)
        );
    }
    assert_eq!(StarterProfile::from_name("arbitrary_relation"), None);
}

#[test]
fn traversability_is_boolean_finite_and_expires_without_rewriting_observations() {
    let profile = StarterProfile::TraversableV1;
    assert!(project_beliefs(&world_request(
        profile,
        ScalarValue::Boolean(true),
        None,
        150
    ))
    .is_err());
    assert!(project_beliefs(&world_request(
        profile,
        ScalarValue::Entity(entity_id(12)),
        Some(200),
        150
    ))
    .is_err());
    let before = world_request(profile, ScalarValue::Boolean(false), Some(200), 150);
    let current = project_beliefs(&before).unwrap();
    assert_eq!(
        current.current().selected(),
        Some(&ExactBeliefValue::new(ScalarValue::Boolean(false)))
    );
    let after = world_request(profile, ScalarValue::Boolean(false), Some(200), 250);
    let expired = project_beliefs(&after).unwrap();
    assert_eq!(expired.current().status(), StarterBeliefStatus::Unknown);
    assert_eq!(
        expired.history()[0].selected(),
        current.current().selected()
    );
    assert_eq!(before.claims()[0], after.claims()[0]);
    assert_eq!(before.target().key_hash(), after.target().key_hash());
}

fn world_request(
    profile: StarterProfile,
    value: ScalarValue,
    until: Option<i64>,
    at: i64,
) -> StarterProjectionRequest {
    world_request_with_id(profile, value, until, at, 1)
}

#[test]
fn world_conflicts_and_unknown_validation_do_not_become_last_write_wins() {
    for profile in [
        StarterProfile::NormalLocationV1,
        StarterProfile::ObservedAtV1,
        StarterProfile::InsideV1,
        StarterProfile::OnV1,
        StarterProfile::InRoomV1,
        StarterProfile::TraversableV1,
    ] {
        let first_value = if profile == StarterProfile::TraversableV1 {
            ScalarValue::Boolean(false)
        } else {
            ScalarValue::Entity(entity_id(11))
        };
        let second_value = if profile == StarterProfile::TraversableV1 {
            ScalarValue::Boolean(true)
        } else {
            ScalarValue::Entity(entity_id(12))
        };
        let first = world_request_with_id(profile, first_value, Some(200), 150, 1);
        let second = world_request_with_id(profile, second_value, Some(200), 150, 2);
        let claims = [first.claims(), second.claims()].concat();
        let evidence = [first.evidence_relations(), second.evidence_relations()].concat();
        let validators = [first.validator_results(), second.validator_results()].concat();
        let target = first.target().clone();
        let forward = StarterProjectionRequest::new(
            target.clone(),
            claims.clone(),
            vec![],
            evidence.clone(),
            validators.clone(),
        );
        let reverse = StarterProjectionRequest::new(
            target.clone(),
            claims.into_iter().rev().collect(),
            vec![],
            evidence.into_iter().rev().collect(),
            validators.into_iter().rev().collect(),
        );
        let result = project_beliefs(&forward).unwrap();
        assert_eq!(result.current().status(), StarterBeliefStatus::Disputed);
        assert!(result.current().selected().is_none());
        assert_eq!(result.current().alternatives().len(), 2);
        assert_eq!(result, project_beliefs(&reverse).unwrap());
        let unvalidated = StarterProjectionRequest::new(
            target,
            first.claims().to_vec(),
            vec![],
            first.evidence_relations().to_vec(),
            vec![],
        );
        assert_eq!(
            project_beliefs(&unvalidated).unwrap().current().status(),
            StarterBeliefStatus::Unknown
        );
    }
}

fn world_request_with_id(
    profile: StarterProfile,
    value: ScalarValue,
    until: Option<i64>,
    at: i64,
    suffix: u8,
) -> StarterProjectionRequest {
    let claim = Claim::record(
        NewClaim::new(
            claim_id(suffix),
            ClaimProposition::new(
                entity_id(10),
                Predicate::new(profile.predicate()).unwrap(),
                value,
                None,
            ),
            WorldValidInterval::new(timestamp(100, 0), until.map(|end| timestamp(end, 0))).unwrap(),
            provenance(suffix),
            scope(4),
            EmbodimentConstraints::new(vec![]).unwrap(),
            None,
            Probability::new(0.8).unwrap(),
            ClaimStatus::Proposed,
            StructuredValue::empty(),
        )
        .unwrap(),
        RecordedTime::new(timestamp(500, 0)),
    );
    let at = timestamp(at, 0);
    let validations = supported_validations(&[&claim], at);
    StarterProjectionRequest::new(
        StarterProjectionTarget::new(
            entity_id(10),
            Predicate::new(profile.predicate()).unwrap(),
            scope(4),
            profile,
            at,
        ),
        vec![claim],
        vec![],
        vec![evidence(30 + suffix, claim_id(suffix), 40 + suffix, 0, 4)],
        validations,
    )
}

fn request(
    subject: EntityId,
    evaluated_at: ExactTimestamp,
    claims: Vec<Claim>,
    relations: Vec<ClaimRelation>,
    evidence_relations: Vec<ClaimEvidenceRelation>,
    validator_results: Vec<BoundValidatorResult>,
    scope_suffix: u8,
) -> StarterProjectionRequest {
    StarterProjectionRequest::new(
        StarterProjectionTarget::new(
            subject,
            Predicate::new("owned_by").unwrap(),
            scope(scope_suffix),
            StarterProfile::OwnedByV1,
            evaluated_at,
        ),
        claims,
        relations,
        evidence_relations,
        validator_results,
    )
}

fn ownership_claim(
    id_suffix: u8,
    subject: EntityId,
    owner: EntityId,
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    confidence: f64,
) -> Claim {
    ownership_claim_with_status(
        id_suffix,
        subject,
        owner,
        start,
        end,
        confidence,
        ClaimStatus::Raw,
    )
}

#[allow(clippy::too_many_arguments)]
fn ownership_claim_with_status(
    id_suffix: u8,
    subject: EntityId,
    owner: EntityId,
    start: ExactTimestamp,
    end: Option<ExactTimestamp>,
    confidence: f64,
    status: ClaimStatus,
) -> Claim {
    let append = NewClaim::new(
        claim_id(id_suffix),
        ClaimProposition::new(
            subject,
            Predicate::new("owned_by").unwrap(),
            ScalarValue::Entity(owner),
            None,
        ),
        WorldValidInterval::new(start, end).unwrap(),
        provenance(id_suffix),
        scope(4),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(confidence).unwrap(),
        status,
        StructuredValue::empty(),
    )
    .unwrap();
    Claim::record(
        append,
        RecordedTime::new(timestamp(500, u32::from(id_suffix))),
    )
}

fn supported_validations(
    claims: &[&Claim],
    evaluated_at: ExactTimestamp,
) -> Vec<BoundValidatorResult> {
    claims
        .iter()
        .flat_map(|claim| {
            let mut validations = base_validations(claim.claim_id(), evaluated_at);
            let expiry = if claim.valid_time().contains(evaluated_at) {
                bound(
                    claim.claim_id(),
                    evaluated_at,
                    ValidatorKind::Expiry,
                    ValidatorVerdict::Support,
                    ReasonCode::ClaimCurrent,
                )
            } else if evaluated_at < claim.valid_time().start() {
                bound(
                    claim.claim_id(),
                    evaluated_at,
                    ValidatorKind::Expiry,
                    ValidatorVerdict::Unknown,
                    ReasonCode::ClaimNotYetValid,
                )
            } else {
                bound(
                    claim.claim_id(),
                    evaluated_at,
                    ValidatorKind::Expiry,
                    ValidatorVerdict::Unknown,
                    ReasonCode::ClaimExpired,
                )
            };
            validations.push(expiry);
            validations
        })
        .collect()
}

fn base_validations(claim_id: ClaimId, evaluated_at: ExactTimestamp) -> Vec<BoundValidatorResult> {
    vec![
        bound(
            claim_id,
            evaluated_at,
            ValidatorKind::Schema,
            ValidatorVerdict::Support,
            ReasonCode::ClaimSchemaValid,
        ),
        bound(
            claim_id,
            evaluated_at,
            ValidatorKind::Signature,
            ValidatorVerdict::Support,
            ReasonCode::SourceSignatureValid,
        ),
        bound(
            claim_id,
            evaluated_at,
            ValidatorKind::SourceRegistration,
            ValidatorVerdict::Support,
            ReasonCode::SourcePolicyMatchedLocalCandidate,
        ),
    ]
}

fn bound(
    claim_id: ClaimId,
    evaluated_at: ExactTimestamp,
    kind: ValidatorKind,
    verdict: ValidatorVerdict,
    reason: ReasonCode,
) -> BoundValidatorResult {
    BoundValidatorResult::new(
        ValidationTarget::claim(claim_id),
        evaluated_at,
        ValidatorResult::new(kind, verdict, [reason]).unwrap(),
    )
}

fn relation(
    id_suffix: u8,
    kind: ClaimRelationKind,
    source: ClaimId,
    target: ClaimId,
    scope_suffix: u8,
) -> ClaimRelation {
    ClaimRelation::record(
        NewClaimRelation::new(
            edge_id(id_suffix),
            source,
            target,
            kind,
            EdgeProvenance::new(provenance(id_suffix), None),
            edge_scope(scope_suffix),
            StructuredValue::empty(),
        )
        .unwrap(),
        RecordedTime::new(timestamp(600, u32::from(id_suffix))),
    )
}

fn evidence(
    id_suffix: u8,
    claim_id: ClaimId,
    event_suffix: u8,
    ordinal: u32,
    scope_suffix: u8,
) -> ClaimEvidenceRelation {
    ClaimEvidenceRelation::record(
        NewClaimEvidenceRelation::new(
            edge_id(id_suffix),
            claim_id,
            EventEvidenceReferenceKey::new(event_id(event_suffix), ordinal).unwrap(),
            EvidenceRelationKind::Supports,
            EdgeProvenance::new(provenance(id_suffix), None),
            edge_scope(scope_suffix),
            StructuredValue::empty(),
        ),
        RecordedTime::new(timestamp(700, u32::from(id_suffix))),
    )
}

fn provenance(suffix: u8) -> ClaimProvenance {
    ClaimProvenance::new(
        event_id(suffix),
        actor_id(3),
        Proposer::Service(ProposerVersion::new("belief-test/v1").unwrap()),
    )
}

fn scope(suffix: u8) -> ClaimScope {
    ClaimScope::new(
        site_id(suffix),
        ScopeDimensions::new(scope_id(suffix), None, None, None, None, None),
        token("belief-test"),
        None,
        vec![],
        PrivacyClass::SiteInternal,
    )
    .unwrap()
}

fn edge_scope(suffix: u8) -> EdgeScope {
    EdgeScope::new(scope_id(suffix), site_id(suffix), token("belief-test"))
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
fn deterministic_shuffle<T>(values: &mut [T], mut state: u64) {
    for index in (1..values.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        values.swap(
            index,
            usize::try_from(state).unwrap_or(usize::MAX) % (index + 1),
        );
    }
}
const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
