use engram_core::claim::{
    AuthorityEpoch, AuthorityId, AuthorityReceipt, Capability, Claim, ClaimError, ClaimProposition,
    ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints, EmbodimentRequirement,
    ExactTimestamp, FiniteFloat, ModelId, ModelProvenance, NewClaim, Predicate, PrivacyClass,
    Proposer, ProposerVersion, RecordedTime, Region3DValue, ScalarBytes, ScalarText, ScalarValue,
    ScopeDimensions, ScopeId, Sha256Digest, SpatialPoseValue, Unit, WorldValidInterval,
    MAX_EMBODIMENT_REQUIREMENTS_BYTES, MAX_EMBODIMENT_REQUIREMENT_BYTES, MAX_SCALAR_BYTES,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use prost::Message;

#[test]
fn recorder_supplies_record_time_without_changing_append_fingerprint() {
    let new_claim = candidate(Proposer::Human(version("operator-ui-v1")), ClaimStatus::Raw);
    let fingerprint = new_claim.append_fingerprint();
    assert_eq!(
        fingerprint.as_bytes(),
        &[
            138, 116, 251, 90, 252, 166, 132, 39, 64, 167, 235, 234, 107, 147, 26, 127, 252, 64,
            228, 166, 151, 173, 156, 213, 235, 195, 237, 101, 141, 143, 31, 99,
        ]
    );
    let first_record_time = RecordedTime::new(timestamp(1_700_000_100, 123_456_789));
    let second_record_time = RecordedTime::new(timestamp(1_700_000_101, 987_654_321));

    let first = Claim::record(new_claim.clone(), first_record_time);
    let second = Claim::record(new_claim, second_record_time);

    assert_eq!(first.append_fingerprint(), fingerprint);
    assert_eq!(second.append_fingerprint(), fingerprint);
    assert_eq!(first.recorded_at(), first_record_time);
    assert_eq!(second.recorded_at(), second_record_time);
    assert_ne!(first.recorded_at(), second.recorded_at());
    assert_eq!(first.claim_id(), claim_id(1));
    assert_eq!(first.proposition().subject(), entity_id(2));
    assert_eq!(first.scope().tenant_id(), scope_id(6));
    assert_eq!(first.scope().site_id(), site_id(3));
    let authority = first.authority_receipt().unwrap();
    assert_eq!(authority.authority_id(), authority_id(10));
    assert_eq!(authority.epoch(), AuthorityEpoch::new(0));

    let changed_status = candidate(
        Proposer::Human(version("operator-ui-v1")),
        ClaimStatus::Proposed,
    );
    assert_ne!(changed_status.append_fingerprint(), fingerprint);
}

#[test]
fn model_provenance_is_typed_and_model_claims_are_proposals_only() {
    let model = ModelProvenance::new(
        model_id(9),
        version("vlm-3.2"),
        Sha256Digest::from_bytes([0x33; 32]),
        Sha256Digest::from_bytes([0x11; 32]),
        Sha256Digest::from_bytes([0x22; 32]),
    );
    let proposer = Proposer::Model(model.clone());

    assert_eq!(
        NewClaim::new(
            claim_id(1),
            proposition(),
            interval(),
            ClaimProvenance::new(event_id(4), actor_id(5), proposer.clone()),
            scope(),
            embodiment(),
            None,
            Probability::new(0.72).unwrap(),
            ClaimStatus::Corroborated,
            engram_core::claim::StructuredValue::empty(),
        ),
        Err(ClaimError::ModelClaimMustBeProposed)
    );

    let claim = candidate(proposer, ClaimStatus::Proposed);
    let retained = claim.provenance().proposer().model().unwrap();
    assert_eq!(retained.model_id(), model_id(9));
    assert_eq!(retained.model_version().as_str(), "vlm-3.2");
    assert_eq!(retained.content_hash().as_bytes(), &[0x33; 32]);
    assert_eq!(retained.input_hash().as_bytes(), &[0x11; 32]);
    assert_eq!(retained.prompt_hash().as_bytes(), &[0x22; 32]);
}

#[test]
fn model_artifact_content_hash_changes_the_append_fingerprint() {
    let proposer = |content_hash| {
        Proposer::Model(ModelProvenance::new(
            model_id(9),
            version("vlm-3.2"),
            Sha256Digest::from_bytes([content_hash; 32]),
            Sha256Digest::from_bytes([0x11; 32]),
            Sha256Digest::from_bytes([0x22; 32]),
        ))
    };

    let first = candidate(proposer(0x33), ClaimStatus::Proposed);
    let second = candidate(proposer(0x44), ClaimStatus::Proposed);
    assert_ne!(first.append_fingerprint(), second.append_fingerprint());
}

#[test]
fn scope_and_embodiment_retain_bounded_exact_conjunctive_requirements() {
    let portable = EmbodimentConstraints::new(vec![]).unwrap();
    assert!(portable.is_portable());

    let constraints = embodiment();
    assert!(!constraints.is_portable());
    assert_eq!(
        constraints
            .requirements()
            .map(|value| value.capability().as_str())
            .collect::<Vec<_>>(),
        ["sensor.rgb", "payload.kg"]
    );
    assert_eq!(
        EmbodimentConstraints::new(vec![requirement("sensor.rgb"), requirement("sensor.rgb")]),
        Err(ClaimError::DuplicateEmbodimentRequirement)
    );

    let payload = constraints.requirements().nth(1).unwrap();
    assert_eq!(
        payload.minimum(),
        Some(&ScalarValue::Float(FiniteFloat::new(1.0).unwrap()))
    );
    assert_eq!(
        payload.maximum(),
        Some(&ScalarValue::Float(FiniteFloat::new(4.0).unwrap()))
    );
    assert_eq!(payload.unit().unwrap().as_str(), "kg");
    assert_eq!(
        payload.draft_protobuf_bytes(),
        payload.draft_protobuf_bytes()
    );

    let dimensions = ScopeDimensions::new(
        scope_id(6),
        Some(scope_id(7)),
        None,
        Some(scope_id(8)),
        None,
        Some(scope_id(9)),
    );
    assert_eq!(dimensions.organization_id(), Some(scope_id(7)));
    assert_eq!(dimensions.user_id(), Some(scope_id(8)));
    assert_eq!(dimensions.task_id(), Some(scope_id(9)));
    assert_eq!(
        ClaimScope::new(
            site_id(3),
            dimensions,
            token("household-assistance"),
            None,
            vec![token("family"), token("family")],
            PrivacyClass::Personal,
        ),
        Err(ClaimError::DuplicateVisibilityGroup)
    );
}

#[test]
fn authority_and_every_embodiment_field_change_the_append_fingerprint() {
    let proposer = Proposer::Human(version("operator-ui-v1"));
    let baseline = candidate(proposer.clone(), ClaimStatus::Raw).append_fingerprint();
    let changed_authority = candidate_with(
        proposer.clone(),
        ClaimStatus::Raw,
        Some(AuthorityReceipt::new(
            authority_id(11),
            AuthorityEpoch::new(0),
        )),
        embodiment(),
    );
    let changed_epoch = candidate_with(
        proposer.clone(),
        ClaimStatus::Raw,
        Some(AuthorityReceipt::new(
            authority_id(10),
            AuthorityEpoch::new(1),
        )),
        embodiment(),
    );
    assert_ne!(changed_authority.append_fingerprint(), baseline);
    assert_ne!(changed_epoch.append_fingerprint(), baseline);

    let changed_requirements = [
        EmbodimentConstraints::new(vec![
            requirement("sensor.rgb.changed"),
            payload_requirement("payload.kg", 1.0, 4.0, "kg"),
        ])
        .unwrap(),
        EmbodimentConstraints::new(vec![
            requirement("sensor.rgb"),
            payload_requirement("payload.kg", 2.0, 4.0, "kg"),
        ])
        .unwrap(),
        EmbodimentConstraints::new(vec![
            requirement("sensor.rgb"),
            payload_requirement("payload.kg", 1.0, 5.0, "kg"),
        ])
        .unwrap(),
        EmbodimentConstraints::new(vec![
            requirement("sensor.rgb"),
            payload_requirement("payload.kg", 1.0, 4.0, "lb"),
        ])
        .unwrap(),
        EmbodimentConstraints::new(vec![
            payload_requirement("payload.kg", 1.0, 4.0, "kg"),
            requirement("sensor.rgb"),
        ])
        .unwrap(),
    ];
    for requirements in changed_requirements {
        let changed = candidate_with(
            proposer.clone(),
            ClaimStatus::Raw,
            Some(authority_receipt()),
            requirements,
        );
        assert_ne!(changed.append_fingerprint(), baseline);
    }
}

#[test]
fn debug_surfaces_redact_values_ids_scope_and_provenance() {
    let candidate = candidate(
        Proposer::Model(ModelProvenance::new(
            model_id(222),
            version("secret-model-version"),
            Sha256Digest::from_bytes([0xcc; 32]),
            Sha256Digest::from_bytes([0xaa; 32]),
            Sha256Digest::from_bytes([0xbb; 32]),
        )),
        ClaimStatus::Proposed,
    );
    let claim = Claim::record(
        candidate.clone(),
        RecordedTime::new(timestamp(1_799_999_999, 42)),
    );
    let scalar = ScalarValue::String(ScalarText::new("scalar-secret").unwrap());
    let pose = SpatialPoseValue::new(
        "frame-secret",
        [1.25, 2.5, 3.75],
        [0.0, 0.0, 0.0, 1.0],
        vec![0.5],
        "transform-secret",
    )
    .unwrap();
    let region = Region3DValue::new("region-secret", [1.0; 3], [2.0; 3]).unwrap();
    let outputs = vec![
        format!("{candidate:?}"),
        format!("{claim:?}"),
        format!("{:?}", candidate.proposition()),
        format!("{:?}", candidate.proposition().value()),
        format!("{:?}", candidate.provenance()),
        format!("{:?}", candidate.provenance().proposer()),
        format!("{:?}", candidate.provenance().proposer().proposer_type()),
        format!("{:?}", candidate.provenance().proposer().model().unwrap()),
        format!("{:?}", candidate.scope()),
        format!("{:?}", candidate.scope().dimensions()),
        format!("{:?}", candidate.valid_time()),
        format!("{:?}", candidate.embodiment_constraints()),
        format!("{:?}", candidate.authority_receipt()),
        format!("{:?}", authority_receipt()),
        format!("{:?}", authority_id(220)),
        format!("{:?}", ScopeId::from_bytes(uuid_v7(221)).unwrap()),
        format!("{:?}", model_id(222)),
        format!("{scalar:?}"),
        format!("{pose:?}"),
        format!("{region:?}"),
        format!("{:?}", timestamp(1_799_999_999, 42)),
        format!("{:?}", RecordedTime::new(timestamp(1_799_999_999, 42))),
    ];

    for output in outputs {
        assert!(output.contains("REDACTED"));
        for secret in [
            "warehouse.bin_inventory_count",
            "household-assistance",
            "family",
            "sensor.rgb",
            "payload.kg",
            "secret-model-version",
            "scalar-secret",
            "frame-secret",
            "transform-secret",
            "region-secret",
            "1799999999",
            "204",
            "220",
            "221",
            "222",
        ] {
            assert!(!output.contains(secret), "debug leaked {secret}: {output}");
        }
    }
}

#[test]
fn embodiment_wire_budgets_accept_two_maximum_bounds_and_cap_the_aggregate() {
    let maximum = || ScalarValue::Bytes(ScalarBytes::new(vec![0_u8; MAX_SCALAR_BYTES]).unwrap());
    let first = EmbodimentRequirement::new(
        Capability::new("payload.first").unwrap(),
        Some(maximum()),
        Some(maximum()),
        Some(Unit::new("bytes").unwrap()),
    )
    .unwrap();
    let second = EmbodimentRequirement::new(
        Capability::new("payload.second").unwrap(),
        Some(maximum()),
        Some(maximum()),
        Some(Unit::new("bytes").unwrap()),
    )
    .unwrap();

    assert!(first.draft_protobuf_bytes().len() <= MAX_EMBODIMENT_REQUIREMENT_BYTES);
    assert!(EmbodimentConstraints::new(vec![first.clone()]).is_ok());
    assert_eq!(
        EmbodimentConstraints::new(vec![first, second]),
        Err(ClaimError::EmbodimentRequirementsTooLarge)
    );
    assert_eq!(MAX_EMBODIMENT_REQUIREMENTS_BYTES, 4 * 1024 * 1024);
}

#[test]
fn embodiment_bounds_reject_hidden_entity_references() {
    let entity = ScalarValue::Entity(entity_id(44));

    assert_eq!(
        EmbodimentRequirement::new(
            Capability::new("payload.minimum").unwrap(),
            Some(entity.clone()),
            None,
            None,
        ),
        Err(ClaimError::InvalidEmbodimentRequirementBound)
    );
    assert_eq!(
        EmbodimentRequirement::new(
            Capability::new("payload.maximum").unwrap(),
            None,
            Some(entity),
            None,
        ),
        Err(ClaimError::InvalidEmbodimentRequirementBound)
    );
}

#[test]
fn scalar_wire_representation_is_lossless_and_deterministic() {
    let value = ScalarValue::String(ScalarText::new("").unwrap());
    let first = value.draft_protobuf_bytes();
    let second = value.draft_protobuf_bytes();
    let decoded = engram_core::proto::ScalarValue::decode(first.as_slice()).unwrap();

    assert_eq!(first, second);
    assert!(!first.is_empty());
    assert!(matches!(
        decoded.value,
        Some(engram_core::proto::scalar_value::Value::StringValue(value)) if value.is_empty()
    ));
    assert_eq!(value.sha256(), Sha256Digest::digest(&first));
}

fn candidate(proposer: Proposer, status: ClaimStatus) -> NewClaim {
    candidate_with(proposer, status, Some(authority_receipt()), embodiment())
}

fn candidate_with(
    proposer: Proposer,
    status: ClaimStatus,
    authority_receipt: Option<AuthorityReceipt>,
    embodiment: EmbodimentConstraints,
) -> NewClaim {
    NewClaim::new(
        claim_id(1),
        proposition(),
        interval(),
        ClaimProvenance::new(event_id(4), actor_id(5), proposer),
        scope(),
        embodiment,
        authority_receipt,
        Probability::new(0.72).unwrap(),
        status,
        engram_core::claim::StructuredValue::empty(),
    )
    .unwrap()
}

fn proposition() -> ClaimProposition {
    ClaimProposition::new(
        entity_id(2),
        Predicate::new("warehouse.bin_inventory_count").unwrap(),
        ScalarValue::Integer(7),
        Some(Unit::new("count").unwrap()),
    )
}

fn interval() -> WorldValidInterval {
    WorldValidInterval::new(
        timestamp(1_700_000_000, 123_456_789),
        Some(timestamp(1_700_000_010, 987_654_321)),
    )
    .unwrap()
}

fn scope() -> ClaimScope {
    ClaimScope::new(
        site_id(3),
        ScopeDimensions::new(
            scope_id(6),
            Some(scope_id(7)),
            None,
            Some(scope_id(8)),
            None,
            Some(scope_id(9)),
        ),
        token("household-assistance"),
        Some(interval()),
        vec![token("family"), token("robot-fleet")],
        PrivacyClass::Personal,
    )
    .unwrap()
}

fn embodiment() -> EmbodimentConstraints {
    EmbodimentConstraints::new(vec![
        requirement("sensor.rgb"),
        payload_requirement("payload.kg", 1.0, 4.0, "kg"),
    ])
    .unwrap()
}

fn payload_requirement(
    capability: &str,
    minimum: f64,
    maximum: f64,
    unit: &str,
) -> EmbodimentRequirement {
    EmbodimentRequirement::new(
        Capability::new(capability).unwrap(),
        Some(ScalarValue::Float(FiniteFloat::new(minimum).unwrap())),
        Some(ScalarValue::Float(FiniteFloat::new(maximum).unwrap())),
        Some(Unit::new(unit).unwrap()),
    )
    .unwrap()
}

fn requirement(capability: &str) -> EmbodimentRequirement {
    EmbodimentRequirement::new(Capability::new(capability).unwrap(), None, None, None).unwrap()
}

fn authority_receipt() -> AuthorityReceipt {
    AuthorityReceipt::new(authority_id(10), AuthorityEpoch::new(0))
}

fn timestamp(seconds: i64, nanos: u32) -> ExactTimestamp {
    ExactTimestamp::new(seconds, nanos).unwrap()
}

fn version(value: &str) -> ProposerVersion {
    ProposerVersion::new(value).unwrap()
}

fn token(value: &str) -> ScopeValue {
    ScopeValue::new(value).unwrap()
}

fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn entity_id(suffix: u8) -> EntityId {
    EntityId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn site_id(suffix: u8) -> SiteId {
    SiteId::from_bytes(uuid_v7(suffix)).unwrap()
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

fn model_id(suffix: u8) -> ModelId {
    ModelId::from_bytes(uuid_v7(suffix)).unwrap()
}

fn authority_id(suffix: u8) -> AuthorityId {
    AuthorityId::from_bytes(uuid_v7(suffix)).unwrap()
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
