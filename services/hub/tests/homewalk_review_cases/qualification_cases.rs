//! Synthetic admitted owners and actual MCAP bytes, never native qualification.

use super::*;
use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;
use engram_core::proto::{
    homewalk_predicate_teaching::TaughtValue, homewalk_world_candidate::ProposedValue,
    ArtifactVersion, EvidenceObject, EvidenceReference, HomewalkArtifactReference,
    HomewalkCandidateReference, HomewalkObservationMeasurement, HomewalkPredicateTeaching,
    Region3D,
};
use engram_hub::homewalk::admission::{MeasurementProfile, RetainedMeasurementArtifact};
use engram_validators::homewalk_demo::Reason;

mod expiry;
mod probes;
mod savepoint;

const CLOCK: &[u8] = br#"{"contract_version":"engram.homewalk-clock-limits/v1","name":"clock","version":"1","maximum_uncertainty_ns":100}"#;
const FRAME: &[u8] = br#"{"contract_version":"engram.homewalk-frame-limits/v1","name":"frame","version":"1","coordinate_frame":"map","maximum_age_ns":1000000000,"up_axis":"Z"}"#;
const QUALITY: &[u8] = br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.05,"maximum_support_gap_m":0.02}"#;
const MCAP: &[u8] = include_bytes!("../../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");

fn pins() -> [HomewalkArtifactReference; 3] {
    [
        (11, "clock", CLOCK),
        (12, "frame", FRAME),
        (7, "quality", QUALITY),
    ]
    .map(|(kind, name, bytes)| HomewalkArtifactReference {
        kind,
        hash_profile: 1,
        artifact: Some(ArtifactVersion {
            name: name.into(),
            version: "1".into(),
            content_hash: Sha256::digest(bytes).to_vec(),
        }),
    })
}

fn numeric_profile(actor: Uuid) -> MeasurementProfile {
    let refs = pins();
    MeasurementProfile::from_retained(
        RetainedMeasurementArtifact {
            reference: &refs[0],
            bytes: CLOCK,
        },
        RetainedMeasurementArtifact {
            reference: &refs[1],
            bytes: FRAME,
        },
        RetainedMeasurementArtifact {
            reference: &refs[2],
            bytes: QUALITY,
        },
        &[actor],
    )
    .unwrap()
}

fn review_policy(actors: &[Uuid; 5]) -> SourceAdmissionPolicySnapshot {
    let original = ingest_assertion_policy(actors[0], actors[1], actors[2], actors[3], actors[4]);
    let mut body: serde_json::Value = serde_json::from_slice(original.exact_bytes()).unwrap();
    let mut names: Vec<_> = reviewed_source_schema_registrations()
        .iter()
        .map(|r| r.event_type)
        .collect();
    names.sort_unstable();
    for source in body["sources"].as_array_mut().unwrap() {
        source["allowed_event_types"] = serde_json::json!(names);
    }
    SourceAdmissionPolicySnapshot::compile(serde_json::to_vec(&body).unwrap().into_boxed_slice())
        .unwrap()
}

fn bounds(min: f64, max: f64) -> Region3D {
    Region3D {
        coordinate_frame: "map".into(),
        min_x_m: min,
        min_y_m: min,
        min_z_m: min,
        max_x_m: max,
        max_y_m: max,
        max_z_m: max,
    }
}

fn prepared_inputs(
    predicate: &str,
) -> (
    HomewalkVerifiedImportRequest,
    std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
    HomewalkPredicateTeaching,
    HomewalkObservationMeasurement,
) {
    let (mut request, mut payloads) = correlated_payloads();
    let mut batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let refs = pins();
    let candidate = &mut batch.candidates[0];
    candidate.predicate = predicate.into();
    candidate.clock_qualification = Some(refs[0].clone());
    candidate.frame_qualification = Some(refs[1].clone());
    candidate.quality_profile = Some(refs[2].clone());
    candidate.source_frame = "map".into();
    let candidate_hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
    let candidate = candidate.clone();
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let reference = HomewalkCandidateReference {
        source_session_id: batch.source_session_id.clone(),
        source_package_sha256: batch.source_package_sha256.clone(),
        imported_revision: batch.imported_revision,
        candidate_batch_event_id: request.candidate_batch_event_id.clone(),
        candidate_batch_sha256: batch_hash.clone(),
        external_candidate_id: candidate.external_candidate_id.clone(),
        candidate_sha256: candidate_hash.clone(),
    };
    request
        .import_request
        .as_mut()
        .unwrap()
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    payloads.insert(
        request.candidate_batch_event_id.clone(),
        batch.encode_to_vec(),
    );
    let mut assessment = HomewalkCandidateAssessment::decode(
        payloads[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    payloads.insert(
        request.candidate_assessment_event_ids[0].clone(),
        assessment.encode_to_vec(),
    );
    let review_id = &request
        .import_request
        .as_ref()
        .unwrap()
        .review_receipt_event_ids[0];
    let mut review = HomewalkReviewReceipt::decode(payloads[review_id].as_slice()).unwrap();
    review.reviewed_candidate_batch_sha256 = batch_hash;
    review.candidate_sha256 = candidate_hash;
    payloads.insert(review_id.clone(), review.encode_to_vec());
    let mut native = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    native.members[0].exact_sha256 = Sha256::digest(MCAP).to_vec();
    native.members[0].byte_count = MCAP.len() as u64;
    payloads.insert(
        request.source_verification_event_id.clone(),
        native.encode_to_vec(),
    );
    let Some(ProposedValue::ExternalEntityValue(value)) = candidate.proposed_value else {
        panic!("fixture entity value");
    };
    let teaching = HomewalkPredicateTeaching {
        contract_version: engram_core::homewalk_review_inputs::TEACHING_VERSION.into(),
        candidate: Some(reference.clone()),
        scope: Some(import_scope()),
        subject_external_id: candidate.subject_external_id,
        predicate: candidate.predicate,
        taught_value: Some(TaughtValue::ExternalEntityValue(value)),
        world_valid_time: candidate.world_valid_time,
        source_evidence: candidate.source_evidence.clone(),
        supersedes_teaching_event_id: Vec::new(),
    };
    let measurement = HomewalkObservationMeasurement {
        contract_version: engram_core::homewalk_review_inputs::MEASUREMENT_VERSION.into(),
        candidate: Some(reference),
        source_evidence: candidate.source_evidence,
        clock_qualification: Some(refs[0].clone()),
        frame_qualification: Some(refs[1].clone()),
        quality_profile: Some(refs[2].clone()),
        source_frame: "map".into(),
        measured_at: Some(prost_types::Timestamp {
            seconds: 1_700_000_000,
            nanos: 101,
        }),
        measurement_valid_time: candidate.world_valid_time,
        clock_uncertainty_ns: Some(0),
        subject_bounds: Some(bounds(1.0, 2.0)),
        reference_bounds: Some(bounds(0.0, 3.0)),
        subject_error_bound_m: Some(0.01),
        reference_error_bound_m: Some(0.01),
    };
    (request, payloads, teaching, measurement)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn retained_teaching_and_measurement_use_exact_owner_inputs() {
    let (database, admin, actors, mut store, grants) = owner_fixture().await;
    let (mut request, payloads, teaching, measurement) = prepared_inputs("owned_by");
    // The source owner must resolve the explicitly admitted teaching, not infer
    // it from the fixture's UNRESOLVED identity review.
    let source_id = admit_sources(&mut store, &actors, &grants, &request, &payloads).await;
    let mut input_ids = Vec::new();
    for (source, event_type, payload, grant) in [
        (
            actors[3],
            "engram.homewalk.predicate.taught",
            teaching.encode_to_vec(),
            &grants[3],
        ),
        (
            actors[2],
            "engram.homewalk.observation.measured",
            measurement.encode_to_vec(),
            &grants[2],
        ),
    ] {
        let id = probes::append(
            &mut store,
            source,
            grant,
            event_type,
            payload,
            if source == actors[3] {
                CapabilityKind::Review
            } else {
                CapabilityKind::Import
            },
        )
        .await
        .unwrap();
        request
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .push(id.clone());
        input_ids.push(id);
    }
    request
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .sort();
    let (catalog, path) = catalog(&database, source_id).await;
    store = store.with_mcap_catalog(catalog).unwrap();
    let report = store
        .qualify_reviews_with_measurements(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            &numeric_profile(actors[2]),
        )
        .await
        .unwrap();
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::TeachingConfirmed));
    assert!(
        !report.candidates()[0]
            .reasons()
            .contains(&Reason::GeometryInputUnavailable),
        "explicit ownership teaching is not a missing pixel-geometry check"
    );
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::IdentityUnresolved));
    assert_eq!(report.candidates()[0].dependency_roots().len(), 1);
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    probes::check_teaching(
        &mut store, &actors, &grants, &request, &input_ids, &teaching,
    )
    .await;
    probes::check_model_outputs(&mut store, &actors, &grants, &request, &payloads).await;
    probes::check_source_lifecycle(&mut store, &actors, &grants, &request, &payloads, &path).await;
    let count: i64 = admin
        .query_one("SELECT count(*) FROM engram.claims", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    std::fs::remove_dir_all(path).unwrap();
}

async fn owner_fixture() -> (
    String,
    tokio_postgres::Client,
    [Uuid; 5],
    HomewalkAdmissionStore<'static>,
    Vec<engram_hub::homewalk::admission::IssuedCapability>,
) {
    let (database, admin, _) = import_fixture().await;
    let actors = [
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    ];
    for (actor, role) in actors
        .iter()
        .zip(["ADAPTER", "MODEL", "SERVICE", "HUMAN", "SERVICE"])
    {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])", &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), actor, &role]).await.unwrap();
    }
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        reviewed_source_schema_registrations(),
        review_policy(&actors),
    )
    .await
    .unwrap();
    let mut grants = Vec::new();
    for (actor, role, kind) in [
        (actors[0], SourceRole::Capture, CapabilityKind::Import),
        (actors[1], SourceRole::Model, CapabilityKind::Import),
        (actors[2], SourceRole::Bridge, CapabilityKind::Import),
        (actors[3], SourceRole::Human, CapabilityKind::Review),
    ] {
        grants.push(
            store
                .issue(actor, role, kind, Duration::from_mins(5))
                .await
                .unwrap(),
        );
    }
    (database, admin, actors, store, grants)
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn retained_containment_uses_verified_measurements() {
    geometry_case("inside", Reason::GeometryContained).await;
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn retained_support_uses_explicit_axis_and_contact_limit() {
    geometry_case("on", Reason::GeometrySupported).await;
}

async fn geometry_case(predicate: &str, expected: Reason) {
    let (database, _, actors, mut store, grants) = owner_fixture().await;
    let (mut request, payloads, _, mut measurement) = prepared_inputs(predicate);
    let source_id = admit_sources(&mut store, &actors, &grants, &request, &payloads).await;
    if predicate == "on" {
        measurement.subject_bounds.as_mut().unwrap().min_z_m = 1.01;
        measurement.reference_bounds.as_mut().unwrap().max_z_m = 1.0;
        measurement.subject_error_bound_m = Some(0.001);
        measurement.reference_error_bound_m = Some(0.001);
    }
    let id = probes::append(
        &mut store,
        actors[2],
        &grants[2],
        "engram.homewalk.observation.measured",
        measurement.encode_to_vec(),
        CapabilityKind::Import,
    )
    .await
    .unwrap();
    request
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .push(id.clone());
    request
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .sort();
    let (catalog, path) = catalog(&database, source_id).await;
    store = store.with_mcap_catalog(catalog).unwrap();
    let report = store
        .qualify_reviews_with_measurements(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 101).unwrap(),
            &numeric_profile(actors[2]),
        )
        .await
        .unwrap();
    assert!(report.candidates()[0].reasons().contains(&expected));
    assert!(
        report.candidates()[0]
            .reasons()
            .contains(&Reason::ClockInputUnavailable),
        "matching MCAP log and declared UTC numbers do not establish an epoch correlation"
    );
    assert!(!report.candidates()[0]
        .reasons()
        .contains(&Reason::ObservationFresh));
    assert_eq!(
        report.candidates()[0].verdict(),
        engram_validators::homewalk_demo::Verdict::Unknown
    );
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::ProfileQualificationUnavailable));
    assert!(report.candidates()[0]
        .reasons()
        .contains(&Reason::IdentityUnresolved));
    if predicate == "inside" {
        probes::check_measurements(
            &mut store,
            &actors,
            &grants,
            &request,
            &[Vec::new(), id],
            &measurement,
        )
        .await;
    }
    std::fs::remove_dir_all(path).unwrap();
}

async fn admit_sources(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) -> Uuid {
    admit_sources_with_second_selector(store, actors, grants, request, payloads, false).await
}

async fn admit_sources_with_second_selector(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
    second_selector: bool,
) -> Uuid {
    let inner = request.import_request.as_ref().unwrap();
    for id in inner
        .source_event_ids
        .iter()
        .chain(&inner.review_receipt_event_ids)
    {
        let (index, prototype) = if id == &request.candidate_batch_event_id {
            (1, signed_candidate(actors[1]))
        } else if request.candidate_assessment_event_ids.contains(id) {
            (1, signed_ingest_assertion(actors[1], "assessment"))
        } else if id == &request.source_verification_event_id {
            (2, signed_ingest_assertion(actors[2], "verification"))
        } else if inner.review_receipt_event_ids.contains(id) {
            (3, signed_review(actors[3]))
        } else {
            (0, signed_capture(actors[0]))
        };
        let mut event = EventEnvelope::decode(prototype.as_slice()).unwrap();
        event.event_id.clone_from(id);
        if let Some(payload) = payloads.get(id) {
            event.payload.as_mut().unwrap().value.clone_from(payload);
        } else {
            let payload = event.payload.as_mut().unwrap();
            let mut object = EvidenceObject::decode(payload.value.as_slice()).unwrap();
            object.evidence_id.clone_from(id);
            object.kind = engram_core::proto::EvidenceKind::Mcap as i32;
            object.encrypted = false;
            object.key_reference.clear();
            object.byte_size = MCAP.len() as u64;
            object.sha256 = Sha256::digest(MCAP).to_vec();
            object.mime_type = "application/mcap".into();
            payload.value = object.encode_to_vec();
            event.evidence_refs = vec![EvidenceReference {
                evidence_id: id.clone(),
                channel_or_topic: "/camera/front/raw".into(),
                start_time: Some(prost_types::Timestamp {
                    seconds: 1_700_000_000,
                    nanos: 101,
                }),
                frame_start: Some(0),
                frame_end: Some(1),
                ..Default::default()
            }];
            if second_selector {
                let mut second = event.evidence_refs[0].clone();
                second.frame_start = Some(1);
                second.frame_end = Some(2);
                event.evidence_refs.push(second);
            }
        }
        let registration = *source_schema_registrations()
            .iter()
            .find(|r| r.event_type == event.event_type)
            .unwrap();
        store
            .append_source(
                grants[index].secret(),
                if index == 3 {
                    CapabilityKind::Review
                } else {
                    CapabilityKind::Import
                },
                &sign_synthetic_event(event, registration),
            )
            .await
            .unwrap();
    }
    Uuid::from_slice(&inner.source_evidence[0].event_id).unwrap()
}

async fn catalog(
    database: &str,
    evidence: Uuid,
) -> (
    std::sync::Arc<
        engram_hub::evidence::LocalSiteMcapCatalog<
            engram_hub::evidence::LocalManifestEvidencePolicy,
        >,
    >,
    std::path::PathBuf,
) {
    use engram_append::append::TrustedEventScope;
    let root = std::env::temp_dir().join(format!("engram-e05-owner-{}", Uuid::now_v7()));
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("source.mcap"), MCAP).unwrap();
    let tenant = uuid("01989abc-0000-7000-8000-000000000002");
    let site = uuid("01989abc-0000-7000-8000-000000000003");
    let operator = uuid("01989abc-0000-7000-8000-000000000004");
    let scope = TrustedEventScope::new(tenant, site, operator, Uuid::now_v7(), "fixture").unwrap();
    let manifest = root.join("catalog.json");
    std::fs::write(&manifest, serde_json::to_vec(&serde_json::json!({
        "profile":"engram.local-evidence-catalog/v0", "rootId":"synthetic-qualification",
        "tenantId":tenant.to_string(), "siteId":site.to_string(), "principalId":operator.to_string(), "purpose":"fixture",
        "entries":[{"evidenceId":evidence.to_string(),"relativePath":"source.mcap","contentSha256":format!("{:x}", Sha256::digest(MCAP)),"privacyClass":"SITE_INTERNAL"}]
    })).unwrap()).unwrap();
    let result = engram_hub::evidence::load_local_site_mcap_catalog(
        database,
        &scope,
        &manifest,
        &root,
        index_limits(),
    )
    .await
    .unwrap();
    (std::sync::Arc::new(result), root)
}

fn index_limits() -> engram_mcap_adapter::IndexLimits {
    engram_mcap_adapter::IndexLimits {
        max_file_bytes: 65_536,
        max_record_bytes: 65_536,
        max_chunks: 16,
        max_decoded_chunk_bytes: 65_536,
        max_total_decoded_chunk_bytes: 65_536,
        max_schema_records: 16,
        max_schema_bytes: 65_536,
        max_channel_records: 16,
        max_message_records: 256,
        max_message_bytes: 65_536,
        max_metadata_records: 16,
        max_metadata_bytes: 65_536,
        max_string_bytes: 4096,
        max_attachment_records: 16,
    }
}
