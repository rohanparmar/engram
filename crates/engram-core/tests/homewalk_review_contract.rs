use std::collections::BTreeMap;

use engram_core::homewalk_ingest::decode_verified_import_request;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::homewalk_review::{correlate_reviews, PendingReviewCheck};
use engram_core::proto::{
    homewalk_operation, HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkOperation,
    HomewalkReviewReceipt, HomewalkVerifiedImportRequest,
};
use prost::Message;
use sha2::{Digest, Sha256};

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn golden(kind: &str) -> Vec<u8> {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == "golden" && case["kind"] == kind)
        .unwrap();
    unhex(case["wire_hex"].as_str().unwrap())
}

fn profile() -> WorldMemoryProfile {
    WorldMemoryProfile::decode_exact(
        include_bytes!("../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap()
}

#[test]
fn missing_retained_sources_cannot_pass_correlation() {
    let request = decode_verified_import_request(&golden("import")).unwrap();
    assert!(correlate_reviews(&request, &BTreeMap::new(), &profile()).is_err());
}

#[test]
fn candidate_digest_matches_independent_python_literal_vector() {
    // Existing synthetic operation vector extracted using the Python generated
    // consumer; literal SHA computed separately by Python hashlib, not Rust.
    let wire = unhex("0a1068773a63616e6469646174653a6d7567120d68773a6f626a6563743a6d75671a0f6e6f726d616c5f6c6f636174696f6e220e68773a706c6163653a7368656c6632060a040863107a3a140a1000000000000070008000000000000001100052400807123a0a1273796e7468657469632d6172746966616374120276311a20070707070707070707070707070707070707070707070707070707070707070718016064");
    assert_eq!(
        Sha256::digest(&wire).as_slice(),
        unhex("901d6698e0b615b9032b1a2ed02c9898e44c73dfd9690195080a3fd39eb1a656")
    );
    let value = engram_core::proto::HomewalkWorldCandidate::decode(wire.as_slice()).unwrap();
    assert_eq!(value.encode_to_vec(), wire);
}

// Synthetic exact-byte correlations, not a phone capture or qualified model.
struct Inputs {
    request: HomewalkVerifiedImportRequest,
    batch: HomewalkCandidateBatch,
    assessment: HomewalkCandidateAssessment,
    review: HomewalkReviewReceipt,
}

impl Inputs {
    fn new() -> Self {
        let corpus: serde_json::Value = serde_json::from_str(include_str!(
            "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/operations.json"
        ))
        .unwrap();
        let case = corpus["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["name"] == "candidate_batch")
            .unwrap();
        let operation =
            HomewalkOperation::decode(unhex(case["wire_hex"].as_str().unwrap()).as_slice())
                .unwrap();
        let Some(homewalk_operation::Body::CandidateBatch(mut batch)) = operation.body else {
            panic!("synthetic batch");
        };
        let mut request =
            HomewalkVerifiedImportRequest::decode(golden("import").as_slice()).unwrap();
        let inner = request.import_request.as_mut().unwrap();
        batch.source_session_id.clone_from(&inner.source_session_id);
        batch
            .source_package_sha256
            .clone_from(&inner.source_package_sha256);
        batch.imported_revision = inner.imported_revision;
        batch.candidates.truncate(1);
        batch.candidates[0].source_evidence = vec![inner.source_evidence[0].clone()];
        inner.reviewed_candidate_batch_sha256 = Sha256::digest(batch.encode_to_vec()).to_vec();
        let candidate = &batch.candidates[0];
        let candidate_hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
        let mut assessment =
            HomewalkCandidateAssessment::decode(golden("assessment").as_slice()).unwrap();
        assessment
            .candidate_batch_event_id
            .clone_from(&request.candidate_batch_event_id);
        assessment
            .candidate_batch_sha256
            .clone_from(&inner.reviewed_candidate_batch_sha256);
        assessment.candidate_sha256.clone_from(&candidate_hash);
        assessment
            .external_candidate_id
            .clone_from(&candidate.external_candidate_id);
        let review = HomewalkReviewReceipt {
            contract_version: "engram.homewalk-review/v1".into(),
            source_session_id: inner.source_session_id.clone(),
            source_package_sha256: inner.source_package_sha256.clone(),
            reviewed_candidate_batch_sha256: inner.reviewed_candidate_batch_sha256.clone(),
            candidate_sha256: candidate_hash,
            external_candidate_id: candidate.external_candidate_id.clone(),
            imported_revision: inner.imported_revision,
            source_evidence: candidate.source_evidence.clone(),
            decision: 1,
            ..Default::default()
        };
        Self {
            request,
            batch,
            assessment,
            review,
        }
    }

    fn payloads(&self) -> BTreeMap<Vec<u8>, Vec<u8>> {
        BTreeMap::from([
            (
                self.request.candidate_batch_event_id.clone(),
                self.batch.encode_to_vec(),
            ),
            (
                self.request.source_verification_event_id.clone(),
                golden("verification"),
            ),
            (
                self.request.candidate_assessment_event_ids[0].clone(),
                self.assessment.encode_to_vec(),
            ),
            (
                self.request
                    .import_request
                    .as_ref()
                    .unwrap()
                    .review_receipt_event_ids[0]
                    .clone(),
                self.review.encode_to_vec(),
            ),
        ])
    }
}

#[test]
fn exact_closed_payloads_correlate_but_other_review_bytes_do_not() {
    let mut inputs = Inputs::new();
    let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
    assert!(correlate_reviews(&request, &inputs.payloads(), &profile()).is_ok());
    inputs.review.imported_revision += 1;
    engram_core::homewalk_demo::decode_review_receipt(&inputs.review.encode_to_vec()).unwrap();
    assert!(correlate_reviews(&request, &inputs.payloads(), &profile()).is_err());
}

#[test]
fn every_shape_valid_review_binding_is_checked() {
    for mutation in 0..6 {
        let mut inputs = Inputs::new();
        match mutation {
            0 => inputs.review.source_session_id.push('x'),
            1 => inputs.review.source_package_sha256[0] ^= 1,
            2 => inputs.review.reviewed_candidate_batch_sha256[0] ^= 1,
            3 => inputs.review.candidate_sha256[0] ^= 1,
            4 => inputs.review.external_candidate_id.push('x'),
            5 => inputs.review.source_evidence[0].evidence_ref_ordinal = Some(255),
            _ => unreachable!(),
        }
        engram_core::homewalk_demo::decode_review_receipt(&inputs.review.encode_to_vec()).unwrap();
        let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
        assert!(
            correlate_reviews(&request, &inputs.payloads(), &profile()).is_err(),
            "mutation {mutation}"
        );
    }
}

#[test]
fn assessment_native_and_batch_correlations_are_not_shape_only() {
    for mutation in 0..8 {
        let mut inputs = Inputs::new();
        let mut payloads = inputs.payloads();
        match mutation {
            0 => inputs.assessment.candidate_batch_event_id[15] ^= 1,
            1 => inputs.assessment.candidate_batch_sha256[0] ^= 1,
            2 => inputs.assessment.candidate_sha256[0] ^= 1,
            3 => inputs.assessment.external_candidate_id.push('x'),
            4 => {
                let mut value = engram_core::homewalk_ingest::decode_source_verification(&golden(
                    "verification",
                ))
                .unwrap();
                value.imported_revision += 1;
                payloads.insert(
                    inputs.request.source_verification_event_id.clone(),
                    value.encode_to_vec(),
                );
            }
            5 => inputs.batch.source_session_id.push('x'),
            6 => inputs.batch.candidates[0].subject_external_id.push('x'),
            7 => {
                payloads.remove(
                    &inputs
                        .request
                        .import_request
                        .as_ref()
                        .unwrap()
                        .review_receipt_event_ids[0],
                );
            }
            _ => unreachable!(),
        }
        engram_core::homewalk_ingest::decode_candidate_assessment(
            &inputs.assessment.encode_to_vec(),
        )
        .unwrap();
        engram_core::homewalk_operations::decode_candidate_batch(&inputs.batch.encode_to_vec())
            .unwrap();
        payloads.insert(
            inputs.request.candidate_assessment_event_ids[0].clone(),
            inputs.assessment.encode_to_vec(),
        );
        payloads.insert(
            inputs.request.candidate_batch_event_id.clone(),
            inputs.batch.encode_to_vec(),
        );
        let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
        assert!(
            correlate_reviews(&request, &payloads, &profile()).is_err(),
            "mutation {mutation}"
        );
    }
}

#[test]
fn original_identity_decisions_are_preserved_without_teaching_or_authority() {
    for decision in 1..=4 {
        let mut inputs = Inputs::new();
        inputs.review.decision = decision;
        if decision == 2 {
            inputs.review.target_entity_id = inputs.request.candidate_batch_event_id.clone();
        }
        if decision == 4 {
            inputs.review.alternative_entity_ids =
                vec![inputs.request.candidate_batch_event_id.clone()];
        }
        let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
        let result = correlate_reviews(&request, &inputs.payloads(), &profile()).unwrap();
        assert_eq!(result.reviews()[0].1, inputs.review);
        assert_eq!(result.batch(), &inputs.batch);
        for pending in [
            PendingReviewCheck::SourceAuthentication,
            PendingReviewCheck::CurrentAccess,
            PendingReviewCheck::NativeVerification,
            PendingReviewCheck::ModelQualification,
            PendingReviewCheck::IdentityResolution,
            PendingReviewCheck::EvidenceDerivation,
            PendingReviewCheck::ClockFrameQuality,
            PendingReviewCheck::ProfileQualification,
        ] {
            assert!(result.pending_checks().contains(&pending));
        }
        assert_eq!(result.profile_sha256(), profile().sha256());
    }
}

#[test]
fn five_model_outputs_retain_one_declared_selection_not_five_observations() {
    let mut inputs = Inputs::new();
    let mut payloads = inputs.payloads();
    let first = inputs.request.candidate_assessment_event_ids[0].clone();
    for suffix in 200..204 {
        let mut id = first.clone();
        id[15] = suffix;
        inputs
            .request
            .candidate_assessment_event_ids
            .push(id.clone());
        inputs
            .request
            .import_request
            .as_mut()
            .unwrap()
            .source_event_ids
            .push(id.clone());
        payloads.insert(id, inputs.assessment.encode_to_vec());
    }
    inputs.request.candidate_assessment_event_ids.sort();
    inputs
        .request
        .import_request
        .as_mut()
        .unwrap()
        .source_event_ids
        .sort();
    let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
    let result = correlate_reviews(&request, &payloads, &profile()).unwrap();
    assert_eq!(result.assessments().len(), 5);
    assert_eq!(
        result.source_selections(),
        inputs.batch.candidates[0].source_evidence
    );
    assert!(result
        .pending_checks()
        .contains(&PendingReviewCheck::EvidenceDerivation));
}

#[test]
fn pixels_and_identity_confirmation_do_not_attest_owner_or_normal_location() {
    for predicate in ["owned_by", "normal_location"] {
        let mut inputs = Inputs::new();
        inputs.batch.candidates[0].predicate = predicate.into();
        inputs.batch.candidates[0].proposed_value = Some(
            engram_core::proto::homewalk_world_candidate::ProposedValue::ExternalEntityValue(
                "synthetic:target".into(),
            ),
        );
        let batch_hash = Sha256::digest(inputs.batch.encode_to_vec()).to_vec();
        let candidate_hash = Sha256::digest(inputs.batch.candidates[0].encode_to_vec()).to_vec();
        inputs
            .request
            .import_request
            .as_mut()
            .unwrap()
            .reviewed_candidate_batch_sha256
            .clone_from(&batch_hash);
        inputs
            .assessment
            .candidate_batch_sha256
            .clone_from(&batch_hash);
        inputs.review.reviewed_candidate_batch_sha256 = batch_hash;
        inputs
            .assessment
            .candidate_sha256
            .clone_from(&candidate_hash);
        inputs.review.candidate_sha256 = candidate_hash;
        let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
        let result = correlate_reviews(&request, &inputs.payloads(), &profile()).unwrap();
        assert!(result
            .pending_checks()
            .contains(&PendingReviewCheck::TeachingAttestation));
        assert!(result
            .pending_checks()
            .contains(&PendingReviewCheck::ClockFrameQuality));
    }
}

#[test]
fn second_candidate_requires_requested_review_and_assessment_not_just_present_payloads() {
    let mut inputs = Inputs::new();
    let mut second = inputs.batch.candidates[0].clone();
    second.external_candidate_id.push('z');
    inputs.batch.candidates.push(second.clone());
    let batch_hash = Sha256::digest(inputs.batch.encode_to_vec()).to_vec();
    inputs
        .request
        .import_request
        .as_mut()
        .unwrap()
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    inputs
        .assessment
        .candidate_batch_sha256
        .clone_from(&batch_hash);
    inputs.review.reviewed_candidate_batch_sha256 = batch_hash;
    let mut assessment_id = inputs.request.candidate_assessment_event_ids[0].clone();
    assessment_id[15] = 230;
    let mut review_id = assessment_id.clone();
    review_id[15] = 231;
    inputs
        .request
        .candidate_assessment_event_ids
        .push(assessment_id.clone());
    let inner = inputs.request.import_request.as_mut().unwrap();
    inner.source_event_ids.push(assessment_id.clone());
    inner.source_event_ids.sort();
    inner.review_receipt_event_ids.push(review_id.clone());
    let mut payloads = inputs.payloads();
    let hash = Sha256::digest(second.encode_to_vec()).to_vec();
    let mut assessment = inputs.assessment.clone();
    assessment
        .external_candidate_id
        .clone_from(&second.external_candidate_id);
    assessment.candidate_sha256.clone_from(&hash);
    payloads.insert(assessment_id.clone(), assessment.encode_to_vec());
    let mut review = inputs.review.clone();
    review.external_candidate_id = second.external_candidate_id;
    review.candidate_sha256 = hash;
    payloads.insert(review_id.clone(), review.encode_to_vec());
    let request = decode_verified_import_request(&inputs.request.encode_to_vec()).unwrap();
    assert_eq!(
        correlate_reviews(&request, &payloads, &profile())
            .unwrap()
            .batch()
            .candidates
            .len(),
        2
    );
    // Every payload remains present. Only the requested assessment/review sets
    // omit candidate two, independently, so a successful-prefix bug is exposed.
    for omit_assessment in [true, false] {
        let mut incomplete = inputs.request.clone();
        if omit_assessment {
            incomplete
                .candidate_assessment_event_ids
                .retain(|id| id != &assessment_id);
        } else {
            incomplete
                .import_request
                .as_mut()
                .unwrap()
                .review_receipt_event_ids
                .retain(|id| id != &review_id);
        }
        let request = decode_verified_import_request(&incomplete.encode_to_vec()).unwrap();
        assert!(correlate_reviews(&request, &payloads, &profile()).is_err());
    }
}
