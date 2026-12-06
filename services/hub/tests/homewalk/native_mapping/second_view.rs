//! Two separately signed selected camera messages and two native anchor IDs.

use std::collections::BTreeMap;

use ed25519_dalek::{Signer as _, SigningKey};
use engram_core::proto::{
    homewalk_identity_probability, EventEnvelope, HomewalkCandidateAssessment,
    HomewalkCandidateBatch, HomewalkCandidateReference, HomewalkIdentityProbability,
    HomewalkImportReceipt, HomewalkObservedIdentityDeclaration, HomewalkReviewReceipt,
    HomewalkSourceSelection, HomewalkSourceVerification, HomewalkVerifiedImportRequest,
};
use engram_hub::events::EventAppendDisposition;
use engram_hub::homewalk::admission::CapabilityKind;
use engram_hub::homewalk::consent::{CurrentConsentJournal, InstalledConsentAuthority};
use prost::Message;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{
    assert_canonical_identity, assert_signed_effect, canonical_counts, fixture, id, inputs,
    prepare_with, reconcile, Run,
};

pub(crate) fn two_anchor_fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-mapping-second-view.json"
    ))
    .unwrap()
}

async fn admit_second_capture(all: &Value, run: &mut Run) {
    let original =
        Uuid::from_slice(&run.request.import_request.as_ref().unwrap().source_evidence[0].event_id)
            .unwrap();
    let client = super::super::setup::connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let row = client
        .query_one(
            "SELECT protobuf FROM engram.event_admission_records WHERE event_id=$1",
            &[&original],
        )
        .await
        .unwrap();
    let raw: Vec<u8> = row.get(0);
    let event = EventEnvelope::decode(raw.as_slice()).unwrap();
    let mut reference = event.evidence_refs[0].clone();
    reference.frame_start = Some(1);
    reference.frame_end = Some(2);
    let wire = fixture::signed(
        all,
        fixture::id(&all["source_actors"]["capture"]),
        id(0xa0).as_bytes(),
        engram_core::event::evidence_object_schema_registration(),
        event.payload.unwrap().value,
        vec![reference],
    );
    assert!(matches!(
        run.store
            .append_source(run.grants[0].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
}

#[allow(
    clippy::too_many_lines,
    reason = "keep the complete second source binding, MODEL distribution and HUMAN receipt correlated before signing"
)]
pub(super) fn second_inputs(
    all: &Value,
    target: Uuid,
    decision: i32,
) -> (HomewalkVerifiedImportRequest, BTreeMap<Vec<u8>, Vec<u8>>) {
    let (mut request, original) = inputs(all);
    let mut batch =
        HomewalkCandidateBatch::decode(original[&request.candidate_batch_event_id].as_slice())
            .unwrap();
    let mut assessment = HomewalkCandidateAssessment::decode(
        original[&request.candidate_assessment_event_ids[0]].as_slice(),
    )
    .unwrap();
    let mut verification = HomewalkSourceVerification::decode(
        original[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    let inner = request.import_request.as_mut().unwrap();
    let mut review =
        HomewalkReviewReceipt::decode(original[&inner.review_receipt_event_ids[0]].as_slice())
            .unwrap();
    let parent = HomewalkSourceSelection {
        event_id: id(0xa0).as_bytes().to_vec(),
        evidence_ref_ordinal: Some(0),
    };
    inner.imported_revision = 2;
    inner.source_evidence = vec![parent.clone()];
    inner.review_receipt_event_ids = vec![id(0xa3).as_bytes().to_vec()];
    request.candidate_batch_event_id = id(0xa1).as_bytes().to_vec();
    request.candidate_assessment_event_ids = vec![id(0xa2).as_bytes().to_vec()];
    request.source_verification_event_id = id(0xa4).as_bytes().to_vec();
    batch.imported_revision = 2;
    batch.candidates[0].external_candidate_id = "synthetic-candidate-second-view".into();
    batch.candidates[0].subject_external_id =
        all["second_native_anchor_id"].as_str().unwrap().into();
    batch.candidates[0].source_evidence = vec![parent.clone()];
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate_hash = Sha256::digest(batch.candidates[0].encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    assessment
        .candidate_batch_event_id
        .clone_from(&request.candidate_batch_event_id);
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment
        .external_candidate_id
        .clone_from(&batch.candidates[0].external_candidate_id);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    assessment.identity_distribution = vec![
        HomewalkIdentityProbability {
            candidate: Some(homewalk_identity_probability::Candidate::NewEntity(true)),
            probability_ppm: Some(200_000),
        },
        HomewalkIdentityProbability {
            candidate: Some(homewalk_identity_probability::Candidate::KnownEntityId(
                target.as_bytes().to_vec(),
            )),
            probability_ppm: Some(800_000),
        },
    ];
    if let Some(alternative) = all.get("second_identity_alternative") {
        assessment.identity_distribution[1].probability_ppm = Some(500_000);
        assessment
            .identity_distribution
            .push(HomewalkIdentityProbability {
                candidate: Some(homewalk_identity_probability::Candidate::KnownEntityId(
                    fixture::id(alternative).as_bytes().to_vec(),
                )),
                probability_ppm: Some(300_000),
            });
        assessment.identity_distribution[1..].sort_by_key(|candidate| {
            match candidate.candidate.as_ref().unwrap() {
                homewalk_identity_probability::Candidate::KnownEntityId(id) => id.clone(),
                homewalk_identity_probability::Candidate::NewEntity(_) => unreachable!(),
            }
        });
        review.alternative_entity_ids = vec![fixture::id(alternative).as_bytes().to_vec()];
    }
    review.imported_revision = 2;
    review
        .external_candidate_id
        .clone_from(&batch.candidates[0].external_candidate_id);
    review.candidate_sha256 = candidate_hash;
    review.reviewed_candidate_batch_sha256 = batch_hash;
    review.source_evidence = vec![parent.clone()];
    review.decision = decision;
    if decision == engram_core::proto::HomewalkReviewDecision::ConfirmSame as i32 {
        review.target_entity_id = target.as_bytes().to_vec();
    }
    verification.imported_revision = 2;
    verification.members[0].source = Some(parent);
    inner.source_event_ids = verification
        .documents
        .iter()
        .map(|d| d.source.as_ref().unwrap().event_id.clone())
        .chain(
            [id(0xa0), id(0xa1), id(0xa2), id(0xa4), id(0xa5), id(0x90)]
                .map(|i| i.as_bytes().to_vec()),
        )
        .collect();
    inner.source_event_ids.sort();
    (
        request,
        BTreeMap::from([
            (id(0xa1).as_bytes().to_vec(), batch.encode_to_vec()),
            (id(0xa2).as_bytes().to_vec(), assessment.encode_to_vec()),
            (id(0xa3).as_bytes().to_vec(), review.encode_to_vec()),
            (id(0xa4).as_bytes().to_vec(), verification.encode_to_vec()),
        ]),
    )
}

async fn admit_second_declaration(
    all: &Value,
    run: &mut Run,
    payloads: &BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let batch =
        HomewalkCandidateBatch::decode(payloads[&run.request.candidate_batch_event_id].as_slice())
            .unwrap();
    let inner = run.request.import_request.as_ref().unwrap();
    let candidate = &batch.candidates[0];
    let declaration = HomewalkObservedIdentityDeclaration {
        contract_version: "engram.homewalk-observed-identity/v1".into(),
        candidate: Some(HomewalkCandidateReference {
            source_session_id: inner.source_session_id.clone(),
            source_package_sha256: inner.source_package_sha256.clone(),
            imported_revision: inner.imported_revision,
            candidate_batch_event_id: run.request.candidate_batch_event_id.clone(),
            candidate_batch_sha256: inner.reviewed_candidate_batch_sha256.clone(),
            external_candidate_id: candidate.external_candidate_id.clone(),
            candidate_sha256: Sha256::digest(candidate.encode_to_vec()).to_vec(),
        }),
        slot: 1,
        identity_kind: 1,
        external_identity_id: candidate.subject_external_id.clone(),
        observed_sources: vec![
            HomewalkSourceSelection {
                event_id: id(0x90).as_bytes().to_vec(),
                evidence_ref_ordinal: Some(0),
            },
            inner.source_evidence[0].clone(),
        ],
    };
    let wire = fixture::signed(
        all,
        fixture::id(&all["source_actors"]["bridge"]),
        id(0xa5).as_bytes(),
        engram_core::homewalk_review_inputs::review_input_schema_registrations()[0],
        declaration.encode_to_vec(),
        vec![],
    );
    assert!(matches!(
        run.store
            .append_reviewed_source(run.grants[2].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap()
            .disposition,
        EventAppendDisposition::Accepted(_)
    ));
}

pub(crate) async fn second_view(
    run: &mut Run,
    all: &Value,
    target: Uuid,
    decision: i32,
) -> Result<Vec<u8>, engram_hub::homewalk::admission::HomewalkAdmissionError> {
    admit_second_capture(all, run).await;
    let (request, payloads) = second_inputs(all, target, decision);
    fixture::admit_payloads(all, &mut run.store, &run.grants, &request, &payloads).await;
    run.request = request;
    admit_second_declaration(all, run, &payloads).await;
    run.store
        .resolve_reviews(
            run.grants[2].secret(),
            &run.request.encode_to_vec(),
            &fixture::profile(),
        )
        .await
        .unwrap();
    assert!(
        run.store
            .reconcile_native_import(
                run.grants[2].secret(),
                "native-second-view",
                &run.request.encode_to_vec(),
                &fixture::profile(),
                &mut run.owner
            )
            .await
            .is_err(),
        "the new imported revision must not borrow the first revision's consent binding"
    );
    assert_eq!(canonical_counts().await, [1; 6]);
    bind_second_revision(all, &run.request).await;
    run.store
        .reconcile_native_import(
            run.grants[2].secret(),
            "native-second-view",
            &run.request.encode_to_vec(),
            &fixture::profile(),
            &mut run.owner,
        )
        .await
}

async fn bind_second_revision(all: &Value, request: &HomewalkVerifiedImportRequest) {
    let mut command: Value =
        serde_json::from_str(all["consent"]["binding_utf8"].as_str().unwrap()).unwrap();
    let raw_manifest = fixture::bytes(&all["material"]["documents"][1]["base64"]);
    let manifest_sha256 = format!("{:x}", Sha256::digest(&raw_manifest));
    assert_eq!(
        Sha256::digest(&raw_manifest).as_slice(),
        request
            .import_request
            .as_ref()
            .unwrap()
            .source_manifest_sha256
    );
    command["manifest_sha256"] = manifest_sha256.into();
    let raw = serde_json::to_vec(&command).unwrap();
    let seed = super::super::setup::unhex(
        all["consent"]["public_test_seeds_hex"]["enrollment"]
            .as_str()
            .unwrap(),
    );
    let signer = SigningKey::from_bytes(seed.as_slice().try_into().unwrap());
    let mut preimage = b"ENGRAM\0CURRENT_CONSENT_COMMAND\0V1\0".to_vec();
    preimage.extend(Sha256::digest(
        all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
    ));
    preimage.extend((raw.len() as u64).to_be_bytes());
    preimage.extend(&raw);
    let signature = signer.sign(&preimage).to_bytes();
    let mut receiver = CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(
            all["authority_profile_utf8"].as_str().unwrap().as_bytes(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        receiver
            .bind_manifest(&raw, &signature)
            .await
            .unwrap()
            .revision(),
        2
    );
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_lookalike_second_anchor_remains_distinct_when_human_confirms_new() {
    Box::pin(lookalike(1)).await;
}

#[tokio::test]
#[ignore = "dedicated disposable PostgreSQL: tests/homewalk_demo/native_import_postgres.sh"]
async fn native_mapping_lookalike_second_anchor_remains_unresolved_when_human_abstains() {
    Box::pin(lookalike(4)).await;
}

async fn lookalike(decision: i32) {
    let all = two_anchor_fixture();
    let mut run = prepare_with(all.clone()).await;
    let first_request = run.request.clone();
    let first_wire = reconcile(&mut run).await.unwrap();
    let first = HomewalkImportReceipt::decode(first_wire.as_slice()).unwrap();
    let target = Uuid::from_slice(&first.entity_mappings[0].observed_entity_id).unwrap();
    let second_wire = second_view(&mut run, &all, target, decision).await.unwrap();
    let second = HomewalkImportReceipt::decode(second_wire.as_slice()).unwrap();
    assert_signed_effect(&second).await;
    let first_case = assert_canonical_identity(&first_request, &first).await;
    let second_case = assert_canonical_identity(&run.request, &second).await;
    assert!(first_case.merge().is_none() && second_case.merge().is_none());
    assert_ne!(
        first.entity_mappings[0].observed_entity_id,
        second.entity_mappings[0].observed_entity_id
    );
    assert_ne!(
        first_case.hypothesis().evidence_segment_ids().next(),
        second_case.hypothesis().evidence_segment_ids().next()
    );
    assert_eq!(canonical_counts().await, [2; 6]);
    assert_eq!(
        run.store
            .reconcile_native_import(
                run.grants[2].secret(),
                "native-second-view",
                &run.request.encode_to_vec(),
                &fixture::profile(),
                &mut run.owner
            )
            .await
            .unwrap(),
        second_wire
    );
    assert_eq!(canonical_counts().await, [2; 6]);
    run.request = first_request;
    assert_eq!(reconcile(&mut run).await.unwrap(), first_wire);
    assert_eq!(canonical_counts().await, [2; 6]);
}
