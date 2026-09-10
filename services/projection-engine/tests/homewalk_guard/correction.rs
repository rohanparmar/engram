use super::*;
use engram_core::claim::{AuthorityEpoch, AuthorityId, AuthorityReceipt};
use engram_core::event::correction_schema_registration;
use engram_core::proto::{
    scalar_value, CorrectMemoryRequest, CorrectionAssertion, RequestContext, Scope, TimeInterval,
};
use engram_hub::corrections::{
    CorrectionAuthorizationFuture, CorrectionAuthorizationInput, CorrectionAuthorizationPolicy,
    CorrectionCandidate, CorrectionError, CorrectionIds, CorrectionProjectionFuture,
    CorrectionProjectionRequest, CorrectionProjectionStatus, CorrectionProjector, CorrectionStore,
};
use engram_projection_engine::PostgresCorrectionProjector;

#[path = "correction/scope_latch.rs"]
mod scope_latch;

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn real_correction_owner_retains_homewalk_origin_and_pending_state() {
    check_correction(true).await;
}

#[tokio::test]
#[ignore = "fresh PostgreSQL: tests/homewalk_demo/projection_guard_postgres.sh"]
async fn real_correction_owner_preserves_generic_legacy_projection() {
    check_correction(false).await;
}

async fn check_correction(homewalk: bool) {
    let mut fixture = Fixture::new().await;
    fixture.append(homewalk, 40, 15).await;
    let wire = correction_wire();
    let candidate = CorrectionCandidate::decode(
        wire.clone(),
        ActorId::from_bytes(id(21).into_bytes()).unwrap(),
        CorrectionIds::new(
            ClaimId::from_bytes(id(41).into_bytes()).unwrap(),
            EdgeId::from_bytes(id(50).into_bytes()).unwrap(),
            None,
        )
        .unwrap(),
    )
    .unwrap();
    let registrations = [correction_schema_registration()];
    let mut store = CorrectionStore::open_local_candidate(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
        candidate.context().clone(),
        &registrations,
        policy(),
    )
    .await
    .unwrap();
    let mut projector = ActualProjector {
        wire,
        observed: None,
    };
    let receipt = store
        .correct(candidate, &ScopedFixtureAuthority, &mut projector)
        .await
        .unwrap();
    if homewalk {
        assert_eq!(
            projector.observed,
            Some(Err(CorrectionError::InvalidStoredState))
        );
        assert_eq!(
            receipt.projection_status(),
            CorrectionProjectionStatus::AcceptedPendingProjection
        );
        assert_eq!(projection_counts(&fixture.admin).await, [0, 0, 0]);
    } else {
        assert_eq!(
            projector.observed,
            Some(Ok(CorrectionProjectionStatus::Projected))
        );
        assert_eq!(
            receipt.projection_status(),
            CorrectionProjectionStatus::Projected
        );
        assert_eq!(projection_counts(&fixture.admin).await, [1, 1, 1]);
    }
    assert!(fixture
        .claims
        .get_canonical_claim(ClaimId::from_bytes(id(41).into_bytes()).unwrap())
        .await
        .unwrap()
        .is_some());
}

// The established injectable Authority seam is scoped to this synthetic fixture.
// It is not a deployed Authority service or a Homewalk qualification receipt.
struct ScopedFixtureAuthority;
impl CorrectionAuthorizationPolicy for ScopedFixtureAuthority {
    fn authorize<'a>(
        &'a self,
        input: CorrectionAuthorizationInput<'a>,
    ) -> CorrectionAuthorizationFuture<'a> {
        Box::pin(async move {
            let actor_context = ClaimStoreContext::new(id(2), id(3), id(21), "fixture").unwrap();
            if input.context() != &actor_context
                || input.corrected_owner() != entity(17)
                || input
                    .target()
                    .is_some_and(|target| target.claim_id().into_bytes() != id(40).into_bytes())
            {
                return Err(CorrectionError::Unauthorized);
            }
            Ok(AuthorityReceipt::new(
                AuthorityId::from_bytes(id(80).into_bytes()).unwrap(),
                AuthorityEpoch::new(1),
            ))
        })
    }
}

// Load actual committed inputs before supplying the real projector its trusted
// generic validator batch. No projection result or qualification is mocked.
struct ActualProjector {
    wire: Vec<u8>,
    observed: Option<Result<CorrectionProjectionStatus, CorrectionError>>,
}
impl CorrectionProjector for ActualProjector {
    fn project(
        &mut self,
        projection: CorrectionProjectionRequest,
    ) -> CorrectionProjectionFuture<'_> {
        Box::pin(async move {
            let mut claims = ClaimStore::open_local_candidate(
                &std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap(),
                projection.context().clone(),
            )
            .await
            .unwrap();
            let claim = claims
                .get_canonical_claim(projection.new_claim_id())
                .await
                .unwrap()
                .unwrap();
            let trusted = request(&claim, &self.wire);
            let mut owner = PostgresCorrectionProjector::new(
                PostgresProjectionRepository::new(connect("ENGRAM_SITE_LEDGER_TEST_URL").await),
                time(5),
                trusted.validator_results().to_vec(),
            )
            .unwrap();
            let result = owner.project(projection).await;
            self.observed = Some(result);
            result
        })
    }
}

fn correction_wire() -> Vec<u8> {
    let mut envelope = EventEnvelope::decode(signed_source(true).as_slice()).unwrap();
    let mut start = envelope.observed_at.unwrap();
    start.seconds = time(0).seconds();
    start.nanos = 0;
    let mut end = start;
    end.seconds = time(10).seconds();
    let correction = CorrectMemoryRequest {
        context: Some(RequestContext {
            request_id: id(34).as_bytes().to_vec(),
            principal_id: id(21).as_bytes().to_vec(),
            tenant_id: id(2).as_bytes().to_vec(),
            site_id: id(3).as_bytes().to_vec(),
            purpose: "fixture".into(),
            trace_id: envelope.trace_id.clone(),
            span_id: vec![0x22; 8],
            ..RequestContext::default()
        }),
        target_claim_ids: vec![id(40).as_bytes().to_vec()],
        target_belief_ids: vec![],
        correction: Some(CorrectionAssertion {
            subject_entity_id: id(15).as_bytes().to_vec(),
            predicate: "owned_by".into(),
            corrected_value: Some(engram_core::proto::ScalarValue {
                value: Some(scalar_value::Value::EntityId(id(17).as_bytes().to_vec())),
            }),
        }),
        scope: Some(Scope {
            tenant_id: id(2).as_bytes().to_vec(),
            site_id: id(3).as_bytes().to_vec(),
            purpose: "fixture".into(),
            privacy_class: engram_core::proto::PrivacyClass::SensitivePersonal as i32,
            ..Scope::default()
        }),
        valid_time: Some(TimeInterval {
            start: Some(start),
            end: Some(end),
        }),
        evidence_refs: vec![],
        reason: "Synthetic direct correction source guard fixture".into(),
    };
    let registration = correction_schema_registration();
    envelope.event_id = id(32).as_bytes().to_vec();
    envelope.content_hash.clear();
    envelope.signature = None;
    envelope.event_type = registration.event_type.into();
    envelope.schema_version = registration.schema_version.into();
    let payload = envelope.payload.as_mut().unwrap();
    payload.type_url = registration.payload_type_url.into();
    payload.value = correction.encode_to_vec();
    let key = signing_key(21);
    sign(
        &SchemaAdmission::new(&[registration])
            .unwrap()
            .decode(&envelope.encode_to_vec())
            .unwrap(),
        &SigningKeyRecord::new(&key, validity()),
    )
    .unwrap()
    .wire()
    .to_vec()
}
