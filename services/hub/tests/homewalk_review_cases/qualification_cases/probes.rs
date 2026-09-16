use super::*;

type Grants = [engram_hub::homewalk::admission::IssuedCapability];

pub(super) async fn append(
    store: &mut HomewalkAdmissionStore<'_>,
    actor: Uuid,
    grant: &engram_hub::homewalk::admission::IssuedCapability,
    event_type: &str,
    payload: Vec<u8>,
    kind: CapabilityKind,
) -> Result<Vec<u8>, HomewalkAdmissionError> {
    let mut event = EventEnvelope::decode(signed_candidate(actor).as_slice()).unwrap();
    let registration = *reviewed_source_schema_registrations()
        .iter()
        .find(|r| r.event_type == event_type)
        .unwrap();
    event.event_type = event_type.into();
    event.schema_version = registration.schema_version.into();
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: payload,
    });
    let id = event.event_id.clone();
    store
        .append_reviewed_source(
            grant.secret(),
            kind,
            &sign_synthetic_event(event, registration),
        )
        .await?;
    Ok(id)
}

fn replace(
    request: &HomewalkVerifiedImportRequest,
    old: &[u8],
    new: Vec<u8>,
) -> HomewalkVerifiedImportRequest {
    let mut request = request.clone();
    let ids = &mut request.import_request.as_mut().unwrap().source_event_ids;
    ids.retain(|id| id != old);
    ids.push(new);
    ids.sort();
    request
}

async fn evaluate(
    store: &mut HomewalkAdmissionStore<'_>,
    grant: &engram_hub::homewalk::admission::IssuedCapability,
    request: &HomewalkVerifiedImportRequest,
    actor: Uuid,
) -> Result<engram_hub::homewalk::admission::ReviewQualification, HomewalkAdmissionError> {
    store
        .qualify_reviews_with_measurements(
            grant.secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            &numeric_profile(actor),
        )
        .await
}

fn inconsistent_teaching(original: &HomewalkPredicateTeaching) -> Vec<HomewalkPredicateTeaching> {
    let mut cases = Vec::new();
    let mut value = original.clone();
    value.candidate.as_mut().unwrap().candidate_sha256[0] ^= 1;
    cases.push(value);
    let mut value = original.clone();
    value.scope.as_mut().unwrap().site_id = Uuid::now_v7().as_bytes().to_vec();
    cases.push(value);
    let mut value = original.clone();
    value.subject_external_id.push_str("-other");
    cases.push(value);
    let mut value = original.clone();
    value.taught_value = Some(TaughtValue::ExternalEntityValue("other-owner".into()));
    cases.push(value);
    let mut value = original.clone();
    value
        .world_valid_time
        .as_mut()
        .unwrap()
        .start
        .as_mut()
        .unwrap()
        .nanos += 1;
    cases.push(value);
    let mut value = original.clone();
    value.source_evidence[0].evidence_ref_ordinal = Some(1);
    cases.push(value);
    cases
}

pub(super) async fn check_teaching(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &Grants,
    request: &HomewalkVerifiedImportRequest,
    ids: &[Vec<u8>],
    original: &HomewalkPredicateTeaching,
) {
    let mut missing = request.clone();
    missing
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .retain(|id| id != &ids[0]);
    let report = evaluate(store, &grants[2], &missing, actors[2])
        .await
        .unwrap();
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::TeachingInputUnavailable));
    assert!(!report.candidates()[0]
        .reasons()
        .contains(&Reason::TeachingConfirmed));
    assert_eq!(
        append(
            store,
            actors[1],
            &grants[1],
            "engram.homewalk.predicate.taught",
            original.encode_to_vec(),
            CapabilityKind::Import
        )
        .await
        .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    for value in inconsistent_teaching(original) {
        engram_core::homewalk_review_inputs::decode_predicate_teaching(&value.encode_to_vec())
            .unwrap();
        let new = append(
            store,
            actors[3],
            &grants[3],
            "engram.homewalk.predicate.taught",
            value.encode_to_vec(),
            CapabilityKind::Review,
        )
        .await
        .unwrap();
        assert_eq!(
            evaluate(
                store,
                &grants[2],
                &replace(request, &ids[0], new),
                actors[2]
            )
            .await
            .err(),
            Some(HomewalkAdmissionError::InvalidEnvelope)
        );
    }
    let mut superseding = original.clone();
    superseding.supersedes_teaching_event_id = ids[0].clone();
    let new = append(
        store,
        actors[3],
        &grants[3],
        "engram.homewalk.predicate.taught",
        superseding.encode_to_vec(),
        CapabilityKind::Review,
    )
    .await
    .unwrap();
    let report = evaluate(
        store,
        &grants[2],
        &replace(request, &ids[0], new),
        actors[2],
    )
    .await
    .unwrap();
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::TeachingLineageUnavailable));
}

fn inconsistent_measurements(
    original: &HomewalkObservationMeasurement,
) -> Vec<(HomewalkObservationMeasurement, Reason)> {
    let mut cases = Vec::new();
    let mut value = original.clone();
    value.clock_uncertainty_ns = None;
    cases.push((value, Reason::ClockInputUnavailable));
    let mut value = original.clone();
    value.clock_uncertainty_ns = Some(101);
    cases.push((value, Reason::ClockUncertain));
    let mut value = original.clone();
    value.measured_at.as_mut().unwrap().nanos = 100;
    cases.push((value, Reason::ClockInputUnavailable));
    let mut expired = original.clone();
    expired.measured_at.as_mut().unwrap().nanos = 100;
    expired.measurement_valid_time.as_mut().unwrap().end = Some(prost_types::Timestamp {
        seconds: 1_700_000_000,
        nanos: 101,
    });
    cases.push((expired, Reason::ClockInputUnavailable));
    let mut value = original.clone();
    value.measured_at.as_mut().unwrap().nanos = 102;
    cases.push((value, Reason::ObservationInFuture));
    let mut value = original.clone();
    value.subject_error_bound_m = Some(0.2);
    cases.push((value, Reason::MetricPrecisionInsufficient));
    let mut value = original.clone();
    value
        .quality_profile
        .as_mut()
        .unwrap()
        .artifact
        .as_mut()
        .unwrap()
        .content_hash[0] ^= 1;
    cases.push((value, Reason::MeasurementProfileMismatch));
    let mut value = original.clone();
    value.source_frame = "odom".into();
    value.subject_bounds.as_mut().unwrap().coordinate_frame = "odom".into();
    value.reference_bounds.as_mut().unwrap().coordinate_frame = "odom".into();
    cases.push((value, Reason::MeasurementProfileMismatch));
    cases
}

pub(super) async fn check_measurements(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &Grants,
    request: &HomewalkVerifiedImportRequest,
    ids: &[Vec<u8>],
    original: &HomewalkObservationMeasurement,
) {
    assert_eq!(
        append(
            store,
            actors[3],
            &grants[3],
            "engram.homewalk.observation.measured",
            original.encode_to_vec(),
            CapabilityKind::Review
        )
        .await
        .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let denied = evaluate(store, &grants[2], request, actors[4])
        .await
        .unwrap();
    assert!(denied.candidates()[0]
        .reasons()
        .contains(&Reason::MeasurementProfileMismatch));
    for (value, expected) in inconsistent_measurements(original) {
        engram_core::homewalk_review_inputs::decode_observation_measurement(&value.encode_to_vec())
            .unwrap();
        let new = append(
            store,
            actors[2],
            &grants[2],
            "engram.homewalk.observation.measured",
            value.encode_to_vec(),
            CapabilityKind::Import,
        )
        .await
        .unwrap();
        let report = evaluate(
            store,
            &grants[2],
            &replace(request, &ids[1], new.clone()),
            actors[2],
        )
        .await
        .unwrap();
        assert!(
            report.candidates()[0].reasons().contains(&expected),
            "missing {expected:?}"
        );
        assert!(!report.candidates()[0]
            .reasons()
            .contains(&Reason::ObservationFresh));
        let mut ambiguous = request.clone();
        ambiguous
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .push(new);
        ambiguous
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .sort();
        let report = evaluate(store, &grants[2], &ambiguous, actors[2])
            .await
            .unwrap();
        assert!(report.candidates()[0]
            .reasons()
            .contains(&Reason::MeasurementAmbiguous));
    }
}

pub(super) async fn check_model_outputs(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &Grants,
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let mut request = request.clone();
    let original = HomewalkCandidateAssessment::decode(
        payloads[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    for confidence in 500_000..500_004 {
        let mut value = original.clone();
        value.initial_confidence_ppm = Some(confidence);
        let new = append(
            store,
            actors[1],
            &grants[1],
            candidate_assessment_schema_registration().event_type,
            value.encode_to_vec(),
            CapabilityKind::Import,
        )
        .await
        .unwrap();
        request
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .push(new.clone());
        request.candidate_assessment_event_ids.push(new);
    }
    request
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .sort();
    request.candidate_assessment_event_ids.sort();
    let report = evaluate(store, &grants[2], &request, actors[2])
        .await
        .unwrap();
    assert_eq!(request.candidate_assessment_event_ids.len(), 5);
    assert_eq!(
        report.candidates()[0].dependency_roots().len(),
        1,
        "five MODEL outputs still derive from one exact retained source message"
    );
}

pub(super) async fn check_source_lifecycle(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &Grants,
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
    directory: &std::path::Path,
) {
    let path = directory.join("source.mcap");
    let moved = directory.join("offline.mcap");
    std::fs::rename(&path, &moved).unwrap();
    let report = evaluate(store, &grants[2], request, actors[2])
        .await
        .unwrap();
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::SourceEvidenceUnavailable));
    assert!(report.normalized_evidence().is_none());
    assert!(report.candidates()[0].dependency_roots().is_empty());
    std::fs::rename(&moved, &path).unwrap();
    std::fs::write(&path, [MCAP, b"changed"].concat()).unwrap();
    let report = evaluate(store, &grants[2], request, actors[2])
        .await
        .unwrap();
    assert_eq!(
        report.candidates()[0].verdict(),
        engram_validators::homewalk_demo::Verdict::Contradict
    );
    assert!(report.normalized_evidence().is_none());
    std::fs::write(&path, MCAP).unwrap();
    let report = evaluate(store, &grants[2], request, actors[2])
        .await
        .unwrap();
    assert_eq!(report.candidates()[0].dependency_roots().len(), 1);
    let mut native = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    native.members[0].exact_sha256[0] ^= 1;
    let id = append(
        store,
        actors[2],
        &grants[2],
        source_verification_schema_registration().event_type,
        native.encode_to_vec(),
        CapabilityKind::Import,
    )
    .await
    .unwrap();
    let mut changed = replace(request, &request.source_verification_event_id, id.clone());
    changed.source_verification_event_id = id;
    let report = evaluate(store, &grants[2], &changed, actors[2])
        .await
        .unwrap();
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::SourceEvidenceCorrupt));
    assert!(report.normalized_evidence().is_none());
}
