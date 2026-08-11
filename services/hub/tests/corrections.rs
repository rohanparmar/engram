use engram_core::claim::{
    AuthorityEpoch, AuthorityId, AuthorityReceipt, Claim, ClaimProposition, ClaimProvenance,
    ClaimStatus, EmbodimentConstraints, NewClaim, Predicate, PrivacyClass, Proposer,
    ProposerVersion, RecordedTime, ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    ClaimRelationKind, EdgeId, EventEvidenceReferenceKey, EvidenceRelationKind,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::event::{CORRECTION_EVENT_TYPE, CORRECTION_SCHEMA_VERSION, CORRECTION_TYPE_URL};
use engram_core::proto::{
    scalar_value, CorrectMemoryRequest, CorrectionAssertion, EventEnvelope, RequestContext,
    ScalarValue as ProtoScalarValue, Scope, TimeInterval,
};
use engram_hub::corrections::{
    CorrectionAuthorizationFuture, CorrectionAuthorizationInput, CorrectionAuthorizationPolicy,
    CorrectionAuthorizationStage, CorrectionCandidate, CorrectionError, CorrectionEvidence,
    CorrectionIds, DenyAllCorrectionAuthorizationPolicy,
};
use prost::Message;
use prost_types::{Any, Timestamp};

const GOLDEN_EVENT: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/golden_event.pb"
));

#[tokio::test]
async fn one_owned_by_correction_prepares_new_history_without_mutating_target() {
    let target = target_claim(entity_id(20));
    let original_owner = target.proposition().value().clone();
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
    )
    .unwrap();
    let prepared = candidate
        .authorize_and_prepare(
            &target,
            &ExplicitAllow(AuthorityReceipt::new(
                authority_id(40),
                AuthorityEpoch::new(7),
            )),
        )
        .await
        .unwrap();

    assert_eq!(target.proposition().value(), &original_owner);
    assert_eq!(prepared.claim().claim_id(), claim_id(30));
    assert_eq!(
        prepared.claim().proposition().value(),
        &engram_core::claim::ScalarValue::Entity(entity_id(21))
    );
    assert_eq!(prepared.claim().status(), ClaimStatus::Proposed);
    assert_eq!(prepared.claim().scope(), target.scope());
    assert_eq!(
        prepared.claim().provenance().source_event_id(),
        event_id(10)
    );
    assert!(prepared.claim().metadata().as_struct().fields.is_empty());
    assert!(prepared.relation().metadata().as_struct().fields.is_empty());
    assert_eq!(prepared.relation().kind(), ClaimRelationKind::Corrects);
    assert_eq!(prepared.relation().source_claim_id(), claim_id(30));
    assert_eq!(prepared.relation().target_claim_id(), target.claim_id());
    assert!(prepared.evidence_relation().is_none());
}

#[tokio::test]
async fn correction_rejects_a_different_target_axis_or_unchanged_owner() {
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
    )
    .unwrap();
    let authorization = ExplicitAllow(AuthorityReceipt::new(
        authority_id(40),
        AuthorityEpoch::new(7),
    ));

    assert!(candidate
        .authorize_and_prepare(&target_claim(entity_id(21)), &authorization)
        .await
        .is_err());

    let mut event = CorrectMemoryRequest::decode(
        EventEnvelope::decode(correction_event_wire(entity_id(21)).as_slice())
            .unwrap()
            .payload
            .unwrap()
            .value
            .as_slice(),
    )
    .unwrap();
    event.correction.as_mut().unwrap().subject_entity_id = id_bytes(99).to_vec();
    let mut envelope =
        EventEnvelope::decode(correction_event_wire(entity_id(21)).as_slice()).unwrap();
    envelope.payload.as_mut().unwrap().value = event.encode_to_vec();
    let mismatched = CorrectionCandidate::decode(
        envelope.encode_to_vec(),
        actor_id(3),
        CorrectionIds::new(claim_id(32), edge_id(33), None).unwrap(),
    )
    .unwrap();
    assert!(mismatched
        .authorize_and_prepare(&target_claim(entity_id(20)), &authorization)
        .await
        .is_err());

    let mut invalid_scope = CorrectMemoryRequest::decode(
        EventEnvelope::decode(correction_event_wire(entity_id(21)).as_slice())
            .unwrap()
            .payload
            .unwrap()
            .value
            .as_slice(),
    )
    .unwrap();
    invalid_scope.scope.as_mut().unwrap().valid_time = Some(TimeInterval {
        start: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: -1,
        }),
        end: None,
    });
    let mut envelope =
        EventEnvelope::decode(correction_event_wire(entity_id(21)).as_slice()).unwrap();
    envelope.payload.as_mut().unwrap().value = invalid_scope.encode_to_vec();
    let invalid_scope = CorrectionCandidate::decode(
        envelope.encode_to_vec(),
        actor_id(3),
        CorrectionIds::new(claim_id(34), edge_id(35), None).unwrap(),
    );

    assert!(matches!(invalid_scope, Err(CorrectionError::InvalidEvent)));

    let disjoint_target = target_claim_with_valid_time(
        entity_id(20),
        WorldValidInterval::new(
            exact_timestamp(1_600_000_000, 0),
            Some(exact_timestamp(1_650_000_000, 0)),
        )
        .unwrap(),
    );
    assert!(matches!(
        candidate
            .authorize_and_prepare(&disjoint_target, &authorization)
            .await,
        Err(CorrectionError::InvalidRequest)
    ));
}

#[test]
fn request_trace_must_match_the_signed_event_trace() {
    let mut envelope = EventEnvelope::decode(correction_event_wire(entity_id(21)).as_slice())
        .expect("correction Event");
    let mut payload =
        CorrectMemoryRequest::decode(envelope.payload.as_ref().expect("payload").value.as_slice())
            .expect("correction payload");
    payload.context.as_mut().expect("context").trace_id = vec![0x44; 16];
    envelope.payload.as_mut().expect("payload").value = payload.encode_to_vec();

    assert!(matches!(
        CorrectionCandidate::decode(
            envelope.encode_to_vec(),
            actor_id(3),
            CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
        ),
        Err(CorrectionError::InvalidRequest)
    ));
}

#[tokio::test]
async fn default_deny_rejects_correction_before_append_content_exists() {
    let target = target_claim(entity_id(20));
    let original_owner = target.proposition().value().clone();
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
    )
    .unwrap();

    let result = candidate
        .authorize_and_prepare(&target, &DenyAllCorrectionAuthorizationPolicy)
        .await;

    assert!(matches!(result, Err(CorrectionError::AuthorityUnavailable)));
    assert_eq!(target.proposition().value(), &original_owner);
}

#[tokio::test]
async fn target_discovery_has_a_target_blind_authority_gate() {
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
    )
    .unwrap();

    assert!(candidate
        .authorize_target_discovery(&DiscoveryAllow)
        .await
        .is_ok());
    assert!(matches!(
        candidate
            .authorize_target_discovery(&DenyAllCorrectionAuthorizationPolicy)
            .await,
        Err(CorrectionError::AuthorityUnavailable)
    ));
}

#[tokio::test]
async fn explicit_unauthorized_policy_rejects_before_append_content_exists() {
    let target = target_claim(entity_id(20));
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(claim_id(30), edge_id(31), None).unwrap(),
    )
    .unwrap();

    let result = candidate
        .authorize_and_prepare(&target, &ExplicitDeny)
        .await;

    assert!(matches!(result, Err(CorrectionError::Unauthorized)));
}

#[tokio::test]
async fn optional_evidence_is_bound_to_the_new_claim_by_exact_event_ordinal() {
    let evidence_key = EventEvidenceReferenceKey::new(event_id(50), 7).unwrap();
    let candidate = CorrectionCandidate::decode(
        correction_event_wire(entity_id(21)),
        actor_id(3),
        CorrectionIds::new(
            claim_id(30),
            edge_id(31),
            Some(CorrectionEvidence::new(edge_id(32), evidence_key)),
        )
        .unwrap(),
    )
    .unwrap();

    let prepared = candidate
        .authorize_and_prepare(
            &target_claim(entity_id(20)),
            &ExplicitAllow(AuthorityReceipt::new(
                authority_id(40),
                AuthorityEpoch::new(7),
            )),
        )
        .await
        .unwrap();
    let evidence = prepared.evidence_relation().unwrap();

    assert_eq!(evidence.edge_id(), edge_id(32));
    assert_eq!(evidence.claim_id(), claim_id(30));
    assert_eq!(evidence.evidence_reference(), evidence_key);
    assert_eq!(evidence.kind(), EvidenceRelationKind::Supports);
}

struct ExplicitAllow(AuthorityReceipt);

struct ExplicitDeny;

struct DiscoveryAllow;

impl CorrectionAuthorizationPolicy for ExplicitAllow {
    fn authorize<'a>(
        &'a self,
        _input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        let receipt = self.0;
        Box::pin(async move { Ok(receipt) })
    }
}

impl CorrectionAuthorizationPolicy for ExplicitDeny {
    fn authorize<'a>(
        &'a self,
        _input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        Box::pin(async { Err(CorrectionError::Unauthorized) })
    }
}

impl CorrectionAuthorizationPolicy for DiscoveryAllow {
    fn authorize<'a>(
        &'a self,
        input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        assert_eq!(input.stage(), CorrectionAuthorizationStage::TargetDiscovery);
        assert!(input.target().is_none());
        Box::pin(async {
            Ok(AuthorityReceipt::new(
                authority_id(40),
                AuthorityEpoch::new(7),
            ))
        })
    }
}

fn correction_event_wire(corrected_owner: EntityId) -> Vec<u8> {
    let mut payload = CorrectMemoryRequest {
        context: Some(RequestContext {
            request_id: id_bytes(9).to_vec(),
            principal_id: id_bytes(3).to_vec(),
            tenant_id: id_bytes(1).to_vec(),
            site_id: id_bytes(2).to_vec(),
            purpose: "memory-correction".to_owned(),
            ..RequestContext::default()
        }),
        target_claim_ids: vec![id_bytes(11).to_vec()],
        target_belief_ids: vec![],
        correction: Some(CorrectionAssertion {
            subject_entity_id: id_bytes(10).to_vec(),
            predicate: "owned_by".to_owned(),
            corrected_value: Some(ProtoScalarValue {
                value: Some(scalar_value::Value::EntityId(
                    corrected_owner.into_bytes().to_vec(),
                )),
            }),
        }),
        scope: Some(Scope {
            tenant_id: id_bytes(1).to_vec(),
            site_id: id_bytes(2).to_vec(),
            purpose: "memory-correction".to_owned(),
            privacy_class: engram_core::proto::PrivacyClass::RestrictedOperational as i32,
            ..Scope::default()
        }),
        valid_time: Some(TimeInterval {
            start: Some(Timestamp {
                seconds: 1_700_000_000,
                nanos: 123,
            }),
            end: None,
        }),
        evidence_refs: vec![],
        reason: "corrected after direct inspection".to_owned(),
    };
    let mut envelope = EventEnvelope::decode(GOLDEN_EVENT).unwrap();
    payload
        .context
        .as_mut()
        .unwrap()
        .trace_id
        .clone_from(&envelope.trace_id);
    payload.context.as_mut().unwrap().span_id = vec![0x22; 8];
    envelope.event_id = id_bytes(10).to_vec();
    envelope.tenant_id = id_bytes(1).to_vec();
    envelope.site_id = id_bytes(2).to_vec();
    envelope.source_actor_id = id_bytes(3).to_vec();
    CORRECTION_EVENT_TYPE.clone_into(&mut envelope.event_type);
    CORRECTION_SCHEMA_VERSION.clone_into(&mut envelope.schema_version);
    envelope.payload = Some(Any {
        type_url: CORRECTION_TYPE_URL.to_owned(),
        value: payload.encode_to_vec(),
    });
    envelope.evidence_refs.clear();
    envelope.encode_to_vec()
}

fn target_claim(owner: EntityId) -> Claim {
    target_claim_with_valid_time(
        owner,
        WorldValidInterval::new(exact_timestamp(1_600_000_000, 0), None).unwrap(),
    )
}

fn target_claim_with_valid_time(owner: EntityId, valid_time: WorldValidInterval) -> Claim {
    Claim::record(
        NewClaim::new(
            claim_id(11),
            ClaimProposition::new(
                entity_id(10),
                Predicate::new("owned_by").unwrap(),
                engram_core::claim::ScalarValue::Entity(owner),
                None,
            ),
            valid_time,
            ClaimProvenance::new(
                event_id(12),
                actor_id(3),
                Proposer::Human(ProposerVersion::new("fixture/v1").unwrap()),
            ),
            claim_scope(),
            EmbodimentConstraints::new(vec![]).unwrap(),
            None,
            Probability::new(0.8).unwrap(),
            ClaimStatus::Corroborated,
            StructuredValue::empty(),
        )
        .unwrap(),
        RecordedTime::new(exact_timestamp(1_650_000_000, 0)),
    )
}

fn claim_scope() -> engram_core::claim::ClaimScope {
    engram_core::claim::ClaimScope::new(
        site_id(2),
        ScopeDimensions::new(scope_id(1), None, None, None, None, None),
        ScopeValue::new("memory-correction").unwrap(),
        None,
        vec![],
        PrivacyClass::RestrictedOperational,
    )
    .unwrap()
}

fn exact_timestamp(seconds: i64, nanos: u32) -> engram_core::claim::ExactTimestamp {
    engram_core::claim::ExactTimestamp::new(seconds, nanos).unwrap()
}

fn id_bytes(suffix: u8) -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[15] = suffix;
    bytes
}

fn actor_id(suffix: u8) -> ActorId {
    ActorId::from_bytes(id_bytes(suffix)).unwrap()
}
fn authority_id(suffix: u8) -> AuthorityId {
    AuthorityId::from_bytes(id_bytes(suffix)).unwrap()
}
fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(id_bytes(suffix)).unwrap()
}
fn edge_id(suffix: u8) -> EdgeId {
    EdgeId::from_bytes(id_bytes(suffix)).unwrap()
}
fn entity_id(suffix: u8) -> EntityId {
    EntityId::from_bytes(id_bytes(suffix)).unwrap()
}
fn event_id(suffix: u8) -> EventId {
    EventId::from_bytes(id_bytes(suffix)).unwrap()
}
fn scope_id(suffix: u8) -> ScopeId {
    ScopeId::from_bytes(id_bytes(suffix)).unwrap()
}
fn site_id(suffix: u8) -> SiteId {
    SiteId::from_bytes(id_bytes(suffix)).unwrap()
}
