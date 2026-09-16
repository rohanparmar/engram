//! Synthetic SERVICE measurement through actual native admission and Inspector consumption.
//! The deliberately long fixture age bound is configuration, never empirical freshness.
use super::*;
#[path = "measured/cli.rs"]
mod cli;
#[path = "measured/http.rs"]
mod http;
use crate::inspector::world::InspectorWorldView;
use engram_core::homewalk_review_inputs::reviewed_source_schema_registrations;
use engram_core::proto::{
    ArtifactVersion, EvidenceReference, HomewalkArtifactReference, HomewalkCandidateAssessment,
    HomewalkCandidateBatch, HomewalkCandidateReference, HomewalkObservationMeasurement,
    HomewalkReviewReceipt, HomewalkVerifiedImportRequest, Region3D,
};
use engram_evidence::{ContentSha256, EvidenceId, LocalLocator, StableLocator};
use engram_hub::events::EventAppendDisposition;
use engram_hub::evidence::{
    EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation, IndexMcap, LocalMcapSource,
    ReadCapability, SiteMcapCatalog,
};
use engram_hub::homewalk::admission::{MeasurementProfile, RetainedMeasurementArtifact};
use engram_validators::homewalk_demo::{Reason, Verdict};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const CLOCK: &[u8] = br#"{"contract_version":"engram.homewalk-clock-limits/v1","name":"clock","version":"1","maximum_uncertainty_ns":100}"#;
// 1e18ns deliberately allows the immutable 2023 synthetic MCAP at today's DB clock.
// This is not a production profile, field threshold or qualified observation.
const FRAME: &[u8] = br#"{"contract_version":"engram.homewalk-frame-limits/v1","name":"frame","version":"1","coordinate_frame":"map","maximum_age_ns":1000000000000000000,"up_axis":"Z"}"#;
const QUALITY: &[u8] = br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.05,"maximum_support_gap_m":0.02}"#;

fn references() -> [HomewalkArtifactReference; 3] {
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
    numeric_profile_for_frame(actor, FRAME)
}
fn numeric_profile_for_frame(actor: Uuid, frame: &[u8]) -> MeasurementProfile {
    let mut refs = references();
    refs[1].artifact.as_mut().unwrap().content_hash = Sha256::digest(frame).to_vec();
    MeasurementProfile::from_retained(
        RetainedMeasurementArtifact {
            reference: &refs[0],
            bytes: CLOCK,
        },
        RetainedMeasurementArtifact {
            reference: &refs[1],
            bytes: frame,
        },
        RetainedMeasurementArtifact {
            reference: &refs[2],
            bytes: QUALITY,
        },
        &[actor],
    )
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
fn measured_inputs(
    all: &serde_json::Value,
) -> (
    HomewalkVerifiedImportRequest,
    BTreeMap<Vec<u8>, Vec<u8>>,
    HomewalkObservationMeasurement,
) {
    let (mut request, mut payloads) = fixture::request_and_payloads(all);
    let mut batch =
        HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let refs = references();
    let candidate = &mut batch.candidates[0];
    candidate.predicate = "inside".into();
    candidate.clock_qualification = Some(refs[0].clone());
    candidate.frame_qualification = Some(refs[1].clone());
    candidate.quality_profile = Some(refs[2].clone());
    candidate.source_frame = "map".into();
    candidate.world_valid_time.as_mut().unwrap().end = None;
    let candidate = candidate.clone();
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate_hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
    let reference = HomewalkCandidateReference {
        source_session_id: batch.source_session_id.clone(),
        source_package_sha256: batch.source_package_sha256.clone(),
        imported_revision: batch.imported_revision,
        candidate_batch_event_id: request.candidate_batch_event_id.clone(),
        candidate_batch_sha256: batch_hash.clone(),
        external_candidate_id: candidate.external_candidate_id.clone(),
        candidate_sha256: candidate_hash.clone(),
    };
    let inner = request.import_request.as_mut().unwrap();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    let mut assessment = HomewalkCandidateAssessment::decode(
        payloads[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    let review_id = &inner.review_receipt_event_ids[0];
    let mut review = HomewalkReviewReceipt::decode(payloads[review_id].as_slice()).unwrap();
    review.reviewed_candidate_batch_sha256 = batch_hash;
    review.candidate_sha256 = candidate_hash;
    payloads.insert(review_id.clone(), review.encode_to_vec());
    payloads.insert(
        request.candidate_batch_event_id.clone(),
        batch.encode_to_vec(),
    );
    payloads.insert(
        request.candidate_assessment_event_ids[0].clone(),
        assessment.encode_to_vec(),
    );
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
    (request, payloads, measurement)
}

#[derive(Clone)]
struct CatalogPolicy(fixture::DocumentPolicy);
impl EvidenceAccessPolicy for CatalogPolicy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
    ) -> bool {
        self.0
            .authorize_catalog_lookup(context, EvidenceOperation::OpenEventReference, evidence)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
        privacy: engram_evidence::PrivacyClass,
    ) -> bool {
        self.0.authorize(
            context,
            EvidenceOperation::OpenEventReference,
            evidence,
            privacy,
        )
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        _: EvidenceOperation,
        evidence: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.0.authorize_source(
            context,
            EvidenceOperation::OpenEventReference,
            evidence,
            locator,
        )
    }
}
fn local_source(directory: &fixture::Directory) -> LocalMcapSource {
    LocalMcapSource::new(
        "native-import-fixture",
        directory.0.clone(),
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
        },
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_explanation_uses_retained_source_and_current_consent() {
    Box::pin(measured_case(Case::Valid)).await;
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_coordinates_preserve_absent_uncertainty() {
    Box::pin(measured_case(Case::AbsentUncertainty)).await;
}

#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_wrong_service_stays_unknown() {
    Box::pin(measured_case(Case::WrongService)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_wrong_profile_stays_unknown() {
    Box::pin(measured_case(Case::WrongProfile)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_unselected_time_stays_unknown() {
    Box::pin(measured_case(Case::WrongMessageTime)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_candidate_hash_substitution_denies_read() {
    Box::pin(measured_case(Case::CandidateHashMismatch)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_source_selector_substitution_denies_read() {
    Box::pin(measured_case(Case::SourceSelectorMismatch)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measurement_missing_normalization_stays_missing() {
    Box::pin(measured_case(Case::MissingNormalization)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_world_native_measured_read_serializes_concurrent_withdrawal() {
    Box::pin(measured_case(Case::ConcurrentWithdrawal)).await;
}
#[tokio::test]
#[ignore = "run through disposable PostgreSQL with actual admission and consent owners"]
async fn inspector_native_measurement_http_preserves_retained_coordinates_and_unknown_uncertainty()
{
    Box::pin(measured_case_using(Case::AbsentUncertainty, Consumer::Http)).await;
}

#[derive(Clone, Copy)]
enum Consumer {
    World,
    Http,
    StartupHttp,
    CliProductionStartup,
    CliEvidenceProductionStartup,
    MissingProfile,
}

#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_wrong_profile_stays_unknown() {
    Box::pin(measured_case_using(Case::WrongProfile, Consumer::Http)).await;
}
#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_wrong_actor_stays_unknown() {
    Box::pin(measured_case_using(Case::WrongService, Consumer::Http)).await;
}
#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_candidate_substitution_refuses_whole_read() {
    Box::pin(measured_case_using(
        Case::CandidateHashMismatch,
        Consumer::Http,
    ))
    .await;
}
#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_selector_substitution_refuses_whole_read() {
    Box::pin(measured_case_using(
        Case::SourceSelectorMismatch,
        Consumer::Http,
    ))
    .await;
}
#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_missing_profile_is_not_configured() {
    Box::pin(measured_case_using(Case::Valid, Consumer::MissingProfile)).await;
}
#[tokio::test]
#[ignore = "actual production native measurement startup through disposable PostgreSQL"]
async fn inspector_native_measurement_pinned_startup_consumes_current_owner() {
    Box::pin(measured_case_using(
        Case::AbsentUncertainty,
        Consumer::StartupHttp,
    ))
    .await;
}

#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_preserves_equal_payload_distinct_events() {
    Box::pin(measured_case_using(
        Case::DuplicateMeasurement,
        Consumer::Http,
    ))
    .await;
}
#[tokio::test]
#[ignore = "actual native measurements through disposable PostgreSQL"]
async fn inspector_native_measurement_http_missing_input_stays_unknown() {
    Box::pin(measured_case_using(Case::MissingInput, Consumer::Http)).await;
}

#[tokio::test]
#[ignore = "actual retained response byte limit through disposable PostgreSQL"]
async fn inspector_native_measurement_http_accepts_bounded_large_fields() {
    Box::pin(measured_case_using(Case::ResponseBytes(1), Consumer::Http)).await;
}
#[tokio::test]
#[ignore = "actual retained response byte limit through disposable PostgreSQL"]
async fn inspector_native_measurement_http_refuses_oversized_retained_response() {
    Box::pin(measured_case_using(
        Case::ResponseBytes(240),
        Consumer::Http,
    ))
    .await;
}

#[tokio::test]
#[ignore = "actual configured Inspector TCP and fresh public Node CLI through disposable PostgreSQL"]
async fn inspector_native_measurement_cli_pinned_startup_consumes_current_owner() {
    Box::pin(measured_case_using(
        Case::AbsentUncertainty,
        Consumer::CliProductionStartup,
    ))
    .await;
}

#[tokio::test]
#[ignore = "actual configured Inspector TCP and fresh source evidence CLI through disposable PostgreSQL"]
async fn inspector_native_evidence_cli_pinned_startup_consumes_current_owner() {
    Box::pin(measured_case_using(
        Case::AbsentUncertainty,
        Consumer::CliEvidenceProductionStartup,
    ))
    .await;
}

#[derive(Clone, Copy)]
enum Case {
    Valid,
    DuplicateMeasurement,
    ResponseBytes(usize),
    MissingInput,
    AbsentUncertainty,
    WrongService,
    WrongProfile,
    WrongMessageTime,
    CandidateHashMismatch,
    SourceSelectorMismatch,
    MissingNormalization,
    ConcurrentWithdrawal,
}
impl Case {
    const fn measurement_count(self) -> usize {
        match self {
            Self::MissingInput => 0,
            Self::DuplicateMeasurement => 2,
            Self::ResponseBytes(count) => count,
            _ => 1,
        }
    }

    const fn invalid_binding(self) -> bool {
        matches!(
            self,
            Self::CandidateHashMismatch | Self::SourceSelectorMismatch
        )
    }
}

async fn measured_case(case: Case) {
    Box::pin(measured_case_using(case, Consumer::World)).await;
}

#[allow(
    clippy::too_many_lines,
    reason = "keep actual setup, consuming assertion, current withdrawal and no-write inventories ordered"
)]
async fn measured_case_using(case: Case, consumer: Consumer) {
    let public_http = !matches!(consumer, Consumer::World);
    let uncertainty = if matches!(case, Case::AbsentUncertainty) {
        None
    } else {
        Some(0)
    };
    let mut all = fixture::fixture();
    all["extra_bridge_event_types"] = serde_json::json!(["engram.homewalk.observation.measured"]);
    if matches!(
        consumer,
        Consumer::StartupHttp
            | Consumer::CliProductionStartup
            | Consumer::CliEvidenceProductionStartup
    ) {
        all["extra_bridge_event_types"] = serde_json::json!([
            "engram.homewalk.observation.measured",
            "engram.homewalk.model.binding.recorded"
        ]);
    }
    let (request, mut payloads, mut measurement) = measured_inputs(&all);
    let model_inputs = if matches!(
        consumer,
        Consumer::StartupHttp
            | Consumer::CliProductionStartup
            | Consumer::CliEvidenceProductionStartup
    ) {
        // The installed mapping reader independently checks all assessment provenance.
        // Retain a genuine registrar binding; it grants no model qualification.
        let event = &request.candidate_assessment_event_ids[0];
        let mut assessment =
            HomewalkCandidateAssessment::decode(payloads[event].as_slice()).unwrap();
        assessment.model_binding_event_id = id(0xc1).as_bytes().to_vec();
        let batch =
            HomewalkCandidateBatch::decode(payloads[&request.candidate_batch_event_id].as_slice())
                .unwrap();
        assessment
            .proposer_version
            .clone_from(&batch.model_artifacts[0].artifact.as_ref().unwrap().version);
        payloads.insert(event.clone(), assessment.encode_to_vec());
        Some((request.clone(), payloads.clone()))
    } else {
        None
    };
    measurement.clock_uncertainty_ns = uncertainty;
    if matches!(case, Case::ResponseBytes(_)) {
        // Valid bounded opaque identifiers make the public JSON large without
        // malformed wire, extra selectors, or exceeding the retained Event cap.
        measurement.source_frame = "f".repeat(256);
        for bounds in [
            &mut measurement.subject_bounds,
            &mut measurement.reference_bounds,
        ] {
            bounds
                .as_mut()
                .unwrap()
                .coordinate_frame
                .clone_from(&measurement.source_frame);
        }
        for reference in [
            &mut measurement.clock_qualification,
            &mut measurement.frame_qualification,
            &mut measurement.quality_profile,
        ] {
            let artifact = reference.as_mut().unwrap().artifact.as_mut().unwrap();
            artifact.name = "n".repeat(256);
            artifact.version = "v".repeat(256);
        }
    }
    if matches!(case, Case::WrongMessageTime) {
        measurement.measured_at.as_mut().unwrap().nanos = 100;
    }
    if matches!(case, Case::CandidateHashMismatch) {
        measurement.candidate.as_mut().unwrap().candidate_sha256 = vec![0x44; 32];
    }
    if matches!(case, Case::SourceSelectorMismatch) {
        measurement.source_evidence[0].evidence_ref_ordinal = Some(1);
    }
    let fixture::Prepared {
        mut store,
        journal,
        grants,
        mut request,
        directory,
        document_manifest,
        document_policy,
    } = fixture::prepare_explicit_inputs(
        &all,
        Some(EvidenceReference {
            channel_or_topic: "/camera/front/raw".into(),
            frame_start: Some(0),
            frame_end: Some(1),
            ..Default::default()
        }),
        (request, payloads),
    )
    .await;
    if let Some((request, payloads)) = model_inputs {
        super::native_mapping::model_binding(&all, &request, &payloads).await;
    }
    let context = fixture::context(&all);
    let installed: serde_json::Value =
        serde_json::from_str(all["source_profile_utf8"].as_str().unwrap()).unwrap();
    let tenant = fixture::id(&installed["tenant_id"]);
    let site = fixture::id(&installed["site_id"]);
    let operator = fixture::id(&installed["operator_actor_id"]);
    let purpose = installed["purpose"].as_str().unwrap();
    let bridge = fixture::id(&all["source_actors"]["bridge"]);
    let measurement_id = id(0xb1);
    let registration = *reviewed_source_schema_registrations()
        .iter()
        .find(|r| r.event_type == "engram.homewalk.observation.measured")
        .unwrap();
    let measurement_wire = fixture::signed(
        &all,
        bridge,
        measurement_id.as_bytes(),
        registration,
        measurement.encode_to_vec(),
        vec![],
    );
    if !matches!(case, Case::MissingInput) {
        assert!(
            request
                .import_request
                .as_ref()
                .unwrap()
                .source_event_ids
                .len()
                + case.measurement_count()
                <= 256
        );
        for index in 0..case.measurement_count() {
            let event = if index == 0 {
                measurement_id
            } else if matches!(case, Case::DuplicateMeasurement) {
                id(0xb2)
            } else {
                id(0x1000 + u64::try_from(index).unwrap())
            };
            let wire = fixture::signed(
                &all,
                bridge,
                event.as_bytes(),
                registration,
                measurement.encode_to_vec(),
                vec![],
            );
            let admitted = store
                .append_reviewed_source(grants[2].secret(), CapabilityKind::Import, &wire)
                .await
                .unwrap();
            assert!(matches!(
                admitted.disposition,
                EventAppendDisposition::Accepted(_)
            ));
            request
                .import_request
                .as_mut()
                .unwrap()
                .source_event_ids
                .push(event.as_bytes().to_vec());
        }
    }
    let inner = request.import_request.as_mut().unwrap();
    inner.source_event_ids.sort();
    let selection = inner.source_evidence[0].clone();
    let evidence_id = EvidenceId::new(Uuid::from_slice(&selection.event_id).unwrap().into_bytes());
    let url = std::env::var("ENGRAM_CURRENT_CONSENT_IMPORT_URL").unwrap();
    let access = EvidenceAccessContext::new(
        *tenant.as_bytes(),
        *site.as_bytes(),
        *operator.as_bytes(),
        purpose,
    )
    .unwrap();
    let catalog = Arc::new(
        SiteMcapCatalog::with_source(
            &url,
            access,
            local_source(&directory),
            ReadCapability::CatalogLocator,
            CatalogPolicy(document_policy.clone()),
        )
        .unwrap(),
    );
    let original = fixture::bytes(&all["selected_member_base64"]);
    assert_eq!(
        original.as_slice(),
        include_bytes!("../../../../../adapters/mcap/fixtures/synthetic-two-channel.mcap")
    );
    let digest: [u8; 32] = Sha256::digest(&original).into();
    let indexed = catalog
        .index_mcap(&IndexMcap {
            evidence_id,
            locator: StableLocator::Local(
                LocalLocator::new("native-import-fixture", "document-10.bin").unwrap(),
            ),
            expected_content: Some(ContentSha256::from_bytes(digest)),
            privacy: engram_evidence::PrivacyClass::SensitivePersonal,
        })
        .await
        .unwrap();
    assert_eq!(indexed.message_count(), 4);
    store = store.with_mcap_catalog(catalog).unwrap();
    // Setup writer only: materialize exact Segment lineage through the existing Import owner.
    // The read below must reopen it, never invoke normalization itself.
    let mut setup_request = request.clone();
    if case.invalid_binding() {
        // Setup only normalizes the genuine candidate selector. The native import
        // and consuming read below retain the invalid measurement Event in their exact source set.
        setup_request
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .retain(|event| event != measurement_id.as_bytes());
    }
    let setup_reason = match case {
        Case::ResponseBytes(_) => Reason::MeasurementProfileMismatch,
        Case::AbsentUncertainty => Reason::ClockInputUnavailable,
        Case::MissingInput => Reason::MeasurementInputUnavailable,
        Case::WrongMessageTime => Reason::ClockInputUnavailable,
        Case::CandidateHashMismatch | Case::SourceSelectorMismatch => {
            Reason::MeasurementInputUnavailable
        }
        Case::MissingNormalization => Reason::SourceEvidenceUnavailable,
        _ => Reason::GeometryContained,
    };
    if !matches!(case, Case::MissingNormalization) {
        let setup_report = store
            .qualify_reviews_with_measurements(
                grants[2].secret(),
                &setup_request.encode_to_vec(),
                &fixture::profile(),
                ExactTimestamp::new(1_700_000_000, 101).unwrap(),
                &numeric_profile(bridge),
            )
            .await
            .unwrap();
        assert!(setup_report.candidates()[0]
            .reasons()
            .contains(&setup_reason));
        assert_eq!(setup_report.candidates()[0].verdict(), Verdict::Unknown);
    }
    let mut native = NativeImportOwner::from_local_sources(
        &context,
        &document_manifest,
        &directory.0,
        document_policy,
        fixture::installation(&all),
        journal,
        fixture::limits(),
    )
    .unwrap();
    let receipt = store
        .reconcile_native_import(
            grants[2].secret(),
            "measured-inspector-read",
            &request.encode_to_vec(),
            &fixture::profile(),
            &mut native,
        )
        .await
        .unwrap();
    let receipt = HomewalkImportReceipt::decode(receipt.as_slice()).unwrap();
    assert_eq!(receipt.phase, HomewalkImportPhase::ReviewPending as i32);
    assert!(receipt.claim_ids.is_empty());
    let import_id = Uuid::from_slice(&receipt.import_id).unwrap();
    let subject = fixture::id(&all["source_actors"]["model"]);
    assert_ne!(subject, operator);
    let grant = store
        .issue(
            subject,
            SourceRole::Model,
            CapabilityKind::MemoryRead,
            Duration::from_mins(2),
        )
        .await
        .unwrap();
    let installed_profile = match case {
        Case::WrongService => numeric_profile(operator),
        Case::WrongProfile => numeric_profile_for_frame(
            bridge,
            String::from_utf8(FRAME.to_vec())
                .unwrap()
                .replace("map", "odom")
                .as_bytes(),
        ),
        _ => numeric_profile(bridge),
    };
    let artifacts = installed_profile.artifact_references().clone();
    let owner = InstalledWorldReadOwner::new(
        store,
        CapabilitySecret::from_header(&grant.secret().expose_header()).unwrap(),
        subject,
        fixture::profile(),
        Some(native),
    );
    let owner = if matches!(consumer, Consumer::MissingProfile) {
        owner
    } else {
        owner.with_measurements(installed_profile)
    };
    let scope = ClaimScope::new(
        SiteId::from_bytes(site.into_bytes()).unwrap(),
        ScopeDimensions::new(
            ScopeId::from_bytes(tenant.into_bytes()).unwrap(),
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(purpose).unwrap(),
        None,
        vec![],
        PrivacyClass::SensitivePersonal,
    )
    .unwrap();
    let inspector = PostgresInspectorData::with_world_owner(
        Arc::new(OwnershipStore::test_candidate(
            &url, tenant, site, operator, purpose,
        )),
        scope,
        owner,
    )
    .unwrap();
    let query = || {
        InspectorWorldRequest::new(
            vec![InspectorWorldKey::new(
                EntityId::from_bytes(id(77).into_bytes()).unwrap(),
                StarterProfile::TraversableV1,
            )],
            ExactTimestamp::new(1_700_000_005, 1).unwrap(),
            InspectorWorldMode::Current,
            32,
            1_048_576,
            vec![import_id],
        )
        .unwrap()
    };
    let admin = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    if matches!(case, Case::MissingNormalization) {
        let missing: i64 = admin
            .query_one(
                "SELECT count(*) FROM engram.homewalk_identity_evidence",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            missing, 0,
            "setup must leave normalization genuinely absent"
        );
    }
    let inspector = if matches!(
        consumer,
        Consumer::StartupHttp
            | Consumer::CliProductionStartup
            | Consumer::CliEvidenceProductionStartup
    ) {
        http::startup::load(
            &all,
            &directory.0,
            &document_manifest,
            &request,
            &admin,
            subject,
            grant.secret(),
            bridge,
            &url,
        )
        .await
    } else {
        inspector
    };
    let baseline = canonical_and_import_rows(&admin).await;
    let start: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let inspector = Arc::new(inspector);
    if matches!(consumer, Consumer::MissingProfile) {
        assert_eq!(
            http::read(Arc::clone(&inspector), import_id).await.status(),
            503
        );
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
        return;
    }
    if public_http {
        if matches!(case, Case::ResponseBytes(count) if count > 1) {
            http::check_byte_refusal(Arc::clone(&inspector), import_id).await;
        } else if case.invalid_binding() {
            assert_eq!(
                http::read(Arc::clone(&inspector), import_id).await.status(),
                400
            );
        } else {
            http::check(
                Arc::clone(&inspector),
                import_id,
                &measurement,
                measurement_id,
                bridge,
                &measurement_wire,
                &artifacts,
                &admin,
                case.measurement_count(),
                if matches!(
                    case,
                    Case::WrongProfile | Case::WrongService | Case::ResponseBytes(_)
                ) {
                    Reason::MeasurementProfileMismatch
                } else {
                    setup_reason
                },
            )
            .await;
        }
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
    }
    let cli_server = if matches!(
        consumer,
        Consumer::CliProductionStartup | Consumer::CliEvidenceProductionStartup
    ) {
        let server = cli::Server::start(
            Arc::clone(&inspector),
            matches!(consumer, Consumer::CliEvidenceProductionStartup),
        )
        .await;
        server
            .check_success(import_id, Arc::clone(&inspector))
            .await;
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
        Some(server)
    } else {
        None
    };
    let read = if matches!(case, Case::ConcurrentWithdrawal) {
        read_while_withdrawal_waits(
            Arc::clone(&inspector),
            query(),
            &all,
            &admin,
            &format!(
                "engram-homewalk-identity-evidence-v1:{tenant}:{site}:{purpose}:{}:{}",
                Uuid::from_slice(&selection.event_id).unwrap(),
                selection.evidence_ref_ordinal.unwrap()
            ),
        )
        .await
    } else {
        inspector.read_world(query()).await
    };
    if case.invalid_binding() {
        assert!(
            matches!(read, Err(InspectorWorldError::InvalidRequest)),
            "retained measurement correlation failure must refuse the whole consuming read"
        );
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
        drop(directory);
        return;
    }
    let view = read.unwrap();
    let end: chrono::DateTime<chrono::Utc> = admin
        .query_one("SELECT clock_timestamp()", &[])
        .await
        .unwrap()
        .get(0);
    let start = ExactTimestamp::new(start.timestamp(), start.timestamp_subsec_nanos()).unwrap();
    let end = ExactTimestamp::new(end.timestamp(), end.timestamp_subsec_nanos()).unwrap();
    assert!(view.entries()[0].revision().is_none());
    assert_eq!(
        view.observation_status(),
        WorldObservationStatus::OwnerUnavailable
    );
    assert_eq!(
        view.native_qualifications().len(),
        1,
        "actual consuming MemoryRead must return the retained native measurement explanation"
    );
    let native = &view.native_qualifications()[0];
    assert_eq!(native.import_id(), import_id);
    let report = native.qualification();
    assert!(start <= report.evaluated_at() && report.evaluated_at() <= end);
    // Canonical v2 import request digest includes its explicit domain, unlike Event-wire hashes.
    let mut expected_request = Sha256::new();
    expected_request.update(b"ENGRAM\0HOMEWALK_IMPORT_REQUEST\0V2\0");
    expected_request.update(request.encode_to_vec());
    assert_eq!(
        report.request_sha256(),
        &<[u8; 32]>::from(expected_request.finalize())
    );
    let expected_measurement_hash: [u8; 32] = Sha256::digest(&measurement_wire).into();
    assert_eq!(
        report
            .source_wire_sha256()
            .get(measurement_id.as_bytes().as_slice()),
        if matches!(case, Case::MissingInput) {
            None
        } else {
            Some(&expected_measurement_hash)
        }
    );
    let candidate = &report.candidates()[0];
    assert_eq!(
        candidate.candidate_id(),
        measurement
            .candidate
            .as_ref()
            .unwrap()
            .external_candidate_id
    );
    let expected_reason = match case {
        Case::WrongService | Case::WrongProfile | Case::ResponseBytes(_) => {
            Reason::MeasurementProfileMismatch
        }
        _ => setup_reason,
    };
    assert!(candidate.reasons().contains(&expected_reason));
    if !matches!(
        case,
        Case::Valid
            | Case::DuplicateMeasurement
            | Case::ConcurrentWithdrawal
            | Case::WrongMessageTime
    ) {
        assert!(!candidate.reasons().contains(&Reason::GeometryContained));
    }
    assert_eq!(report.measurement_sources().len(), case.measurement_count());
    if !matches!(case, Case::MissingInput) {
        assert_eq!(
            report.measurement_sources().len(),
            case.measurement_count(),
            "consuming explanation must expose the actual correlated measurement coordinates"
        );
        let source = &report.measurement_sources()[0];
        assert_eq!(source.event_id(), measurement_id);
        assert_eq!(source.actor_id(), bridge);
        let retained = source.measurement();
        assert_eq!(retained.candidate, measurement.candidate);
        assert_eq!(retained.source_evidence, vec![selection]);
        assert_eq!(
            retained.measured_at,
            Some(prost_types::Timestamp {
                seconds: 1_700_000_000,
                nanos: if matches!(case, Case::WrongMessageTime) {
                    100
                } else {
                    101
                }
            })
        );
        assert_eq!(retained.clock_uncertainty_ns, uncertainty);
        assert_eq!(
            retained.clock_qualification,
            measurement.clock_qualification
        );
        assert_eq!(
            retained.frame_qualification,
            measurement.frame_qualification
        );
        assert_eq!(retained.quality_profile, measurement.quality_profile);
        assert_eq!(retained.source_frame, measurement.source_frame);
    }
    assert!(candidate
        .reasons()
        .contains(&Reason::NativeQualificationUnavailable));
    assert!(candidate
        .reasons()
        .contains(&Reason::ModelQualificationUnavailable));
    assert_eq!(candidate.verdict(), Verdict::Unknown);
    assert!(!candidate.reasons().contains(&Reason::ObservationFresh));
    if matches!(case, Case::MissingNormalization) {
        assert!(candidate.dependency_roots().is_empty());
        assert!(candidate
            .reasons()
            .contains(&Reason::SourceDerivationUnavailable));
    } else {
        assert_eq!(candidate.dependency_roots().len(), 1);
        let root = &candidate.dependency_roots()[0];
        assert_eq!(root.content_sha256(), &digest);
        assert_eq!(root.log_time_ns(), 1_700_000_000_000_000_101);
    }
    if matches!(consumer, Consumer::CliEvidenceProductionStartup) {
        let event = Uuid::from_slice(&measurement.source_evidence[0].event_id).unwrap();
        let frame = all
            .get("selected_frames")
            .and_then(|frames| frames.get(event.to_string()))
            .map_or(0, |value| value.as_u64().unwrap());
        assert!(
            frame <= 1,
            "immutable two-channel fixture has two front-camera records"
        );
        let expected = serde_json::json!({
            "contract_version":"engram.native-source-evidence/draft-v1",
            "import_id":import_id.to_string(),
            "canonical_observations_available":false,
            "semantic_media_decoded":false,
            "request_sha256":crate::inspector::lower_hex(report.request_sha256()),
            "source_policy_sha256":crate::inspector::lower_hex(report.policy_sha256()),
            "event_id":event.to_string(),
            "event_wire_sha256":crate::inspector::lower_hex(report.source_wire_sha256().get(event.as_bytes().as_slice()).unwrap()),
            "reference_ordinal":"0",
            "evidence_id":event.to_string(),
            "selector_profile":"mcap-log-time-channel-order-half-open-v0",
            "content_sha256":crate::inspector::lower_hex(&digest),
            "file_bytes":original.len().to_string(),
            "privacy_class":"SENSITIVE_PERSONAL",
            "topic":"/camera/front/raw",
            "selection":{"start_time_ns":null,"end_time_exclusive_ns":null,"frame_start":frame.to_string(),"frame_end_exclusive":(frame+1).to_string()},
            "messages":[{"message_ordinal":(frame*2).to_string(),"channel_message_ordinal":frame.to_string(),"channel_id":"1","log_time_ns":"1700000000000000101","publish_time_ns":if frame==0 {"1700000000000000001"} else {"1700000000000000102"}}]
        });
        cli_server
            .as_ref()
            .unwrap()
            .check_evidence_success(import_id, expected)
            .await;
        assert_eq!(
            std::fs::read(directory.0.join("document-10.bin")).unwrap(),
            original
        );
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
    }
    if !matches!(case, Case::ConcurrentWithdrawal) {
        assert_eq!(canonical_and_import_rows(&admin).await, baseline);
        let mut withdrawal = fixture::withdrawal_receiver(&all).await;
        withdrawal
            .append(
                all["consent"]["append_utf8"].as_str().unwrap().as_bytes(),
                &setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap()),
            )
            .await
            .unwrap();
    }
    let denied_baseline = canonical_and_import_rows(&admin).await;
    if public_http {
        assert_eq!(
            http::read(Arc::clone(&inspector), import_id).await.status(),
            403
        );
    }
    if let Some(server) = cli_server {
        server.check_denied(import_id).await;
        if matches!(consumer, Consumer::CliEvidenceProductionStartup) {
            server
                .check_evidence_denied(
                    import_id,
                    Uuid::from_slice(&measurement.source_evidence[0].event_id).unwrap(),
                )
                .await;
        }
        server.finish().await;
    }
    assert!(matches!(
        inspector.read_world(query()).await,
        Err(InspectorWorldError::AccessDenied)
    ));
    assert_eq!(canonical_and_import_rows(&admin).await, denied_baseline);
    drop(directory);
}

// This is the existing normalization-reopen lock, reached by explanations after
// the read acquired consent protection. No production hook or extra lock is added.
async fn read_while_withdrawal_waits(
    inspector: Arc<PostgresInspectorData>,
    request: InspectorWorldRequest,
    all: &serde_json::Value,
    admin: &tokio_postgres::Client,
    key: &str,
) -> Result<InspectorWorldView, InspectorWorldError> {
    let gate = setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let gate_pid: i32 = gate
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    gate.query_one("SELECT pg_advisory_lock(hashtextextended($1,0))", &[&key])
        .await
        .unwrap();
    let mut receiver = fixture::withdrawal_receiver(all).await;
    let append = all["consent"]["append_utf8"]
        .as_str()
        .unwrap()
        .as_bytes()
        .to_vec();
    let signature = setup::unhex(all["consent"]["append_signature_hex"].as_str().unwrap());
    let before = canonical_and_import_rows(admin).await;
    let mut reading = tokio::spawn(async move { inspector.read_world(request).await });
    let blocked_reader = tokio::time::timeout(Duration::from_millis(1_500), async {
        loop {
            let rows = admin
                .query(
                    "SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid))",
                    &[&gate_pid],
                )
                .await
                .unwrap();
            if let Some(row) = rows.first() {
                break row.get::<_, i32>(0);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    let mut withdrawing = tokio::spawn(async move { receiver.append(&append, &signature).await });
    let blocked_withdrawal = if let Ok(reader_pid) = blocked_reader {
        tokio::time::timeout(Duration::from_millis(1_500), async {
            loop {
                let blocked: bool = admin.query_one("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))", &[&reader_pid]).await.unwrap().get(0);
                if blocked { break; }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.is_ok()
    } else {
        false
    };
    let premature_read = reading.is_finished();
    let premature_withdrawal = withdrawing.is_finished();
    // Always release the real gate and join/abort tasks before asserting the oracle.
    gate.query_one("SELECT pg_advisory_unlock(hashtextextended($1,0))", &[&key])
        .await
        .unwrap();
    let read = tokio::time::timeout(Duration::from_secs(5), &mut reading).await;
    if read.is_err() {
        reading.abort();
        let _ = reading.await;
    }
    let withdrawal = tokio::time::timeout(Duration::from_secs(5), &mut withdrawing).await;
    if withdrawal.is_err() {
        withdrawing.abort();
        let _ = withdrawing.await;
    }
    let after = canonical_and_import_rows(admin).await;
    // Exact writes of the actual withdrawal owner are permitted. The receiver's
    // signed source Event was admitted before the inventory; read requests are
    // already excluded by the shared inventory. Every other table stays exact.
    let canonical = |rows: Vec<(String, Vec<String>)>| {
        rows.into_iter()
            .filter(|(table, _)| {
                !matches!(
                    table.as_str(),
                    "homewalk_consent_heads"
                        | "homewalk_consent_manifest_bindings"
                        | "homewalk_consent_sources"
                        | "homewalk_consent_deletion_outbox"
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(canonical(after), canonical(before));
    assert!(
        blocked_reader.is_ok(),
        "actual measured evidence reopen must wait on the held database gate"
    );
    assert!(
        blocked_withdrawal,
        "actual withdrawal must be observed waiting on the measured read transaction"
    );
    assert!(!premature_read && !premature_withdrawal);
    assert!(
        matches!(withdrawal, Ok(Ok(Ok(_)))),
        "actual withdrawal must commit after releasing the reader"
    );
    read.expect("read must finish after gate release")
        .expect("read task must join")
}
