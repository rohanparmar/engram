//! Real PostgreSQL/source owner tests using the shared public synthetic signer.

mod qualification_cases;

use super::*;
use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::proto::{
    HomewalkCandidateAssessment, HomewalkCandidateBatch, HomewalkReviewReceipt,
    HomewalkSourceVerification, HomewalkVerifiedImportRequest,
};
use sha2::{Digest, Sha256};

fn golden(kind: &str) -> Vec<u8> {
    let corpus: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/ingest.json"
    ))
    .unwrap();
    let case = corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "golden" && c["kind"] == kind)
        .unwrap();
    case["wire_hex"]
        .as_str()
        .unwrap()
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

pub(super) fn correlated_payloads() -> (
    HomewalkVerifiedImportRequest,
    std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let mut request = HomewalkVerifiedImportRequest::decode(golden("import").as_slice()).unwrap();
    let inner = request.import_request.as_mut().unwrap();
    let mut batch = HomewalkCandidateBatch::decode(candidate_payload().as_slice()).unwrap();
    batch.source_session_id.clone_from(&inner.source_session_id);
    batch
        .source_package_sha256
        .clone_from(&inner.source_package_sha256);
    batch.imported_revision = inner.imported_revision;
    batch.candidates.truncate(1);
    batch.candidates[0]
        .source_evidence
        .clone_from(&inner.source_evidence);
    let batch_hash = Sha256::digest(batch.encode_to_vec()).to_vec();
    let candidate = &batch.candidates[0];
    let candidate_hash = Sha256::digest(candidate.encode_to_vec()).to_vec();
    inner
        .reviewed_candidate_batch_sha256
        .clone_from(&batch_hash);
    let mut assessment =
        HomewalkCandidateAssessment::decode(golden("assessment").as_slice()).unwrap();
    assessment
        .candidate_batch_event_id
        .clone_from(&request.candidate_batch_event_id);
    assessment.candidate_batch_sha256.clone_from(&batch_hash);
    assessment.candidate_sha256.clone_from(&candidate_hash);
    assessment
        .external_candidate_id
        .clone_from(&candidate.external_candidate_id);
    let review = HomewalkReviewReceipt {
        contract_version: "engram.homewalk-review/v1".into(),
        source_session_id: inner.source_session_id.clone(),
        source_package_sha256: inner.source_package_sha256.clone(),
        imported_revision: inner.imported_revision,
        external_candidate_id: candidate.external_candidate_id.clone(),
        candidate_sha256: candidate_hash,
        reviewed_candidate_batch_sha256: batch_hash,
        source_evidence: candidate.source_evidence.clone(),
        decision: 4, // Preserve unresolved; there is no automatic entity creation.
        ..Default::default()
    };
    let payloads = std::collections::BTreeMap::from([
        (
            request.candidate_batch_event_id.clone(),
            batch.encode_to_vec(),
        ),
        (
            request.source_verification_event_id.clone(),
            golden("verification"),
        ),
        (
            request.candidate_assessment_event_ids[0].clone(),
            assessment.encode_to_vec(),
        ),
        (
            inner.review_receipt_event_ids[0].clone(),
            review.encode_to_vec(),
        ),
    ]);
    (request, payloads)
}

pub(super) fn review_profile() -> WorldMemoryProfile {
    WorldMemoryProfile::decode_exact(
        include_bytes!("../../../../config/demo/world-memory-profile.json").to_vec(),
    )
    .unwrap()
}

#[tokio::test]
#[ignore = "run through tests/site-ledger/postgres.sh against disposable PostgreSQL"]
async fn retained_reviews_require_current_controller_and_exact_source_owners() {
    let database = std::env::var("ENGRAM_SITE_LEDGER_TEST_URL").unwrap();
    let (admin, connection) = tokio_postgres::connect(
        &std::env::var("ENGRAM_SITE_LEDGER_TEST_ADMIN_URL").unwrap(),
        NoTls,
    )
    .await
    .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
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
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,$4,ARRAY['fixture'])",
            &[&uuid("01989abc-0000-7000-8000-000000000002"), &uuid("01989abc-0000-7000-8000-000000000003"), actor, &role]).await.unwrap();
    }
    let mut store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        ingest_assertion_policy(actors[0], actors[1], actors[2], actors[3], actors[4]),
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
                .issue(actor, role, kind, Duration::from_mins(1))
                .await
                .unwrap(),
        );
    }
    let (request, payloads) = correlated_payloads();
    admit_review_sources(&mut store, &actors, &grants, &request, &payloads).await;
    let result = store
        .resolve_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile(),
        )
        .await;
    assert!(
        result.is_ok(),
        "retained exact owner sources must resolve: {:?}",
        result.err()
    );
    check_native_document_ordinals(&mut store, &actors, &grants, &request, &payloads).await;
    let qualification = store
        .qualify_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile(),
            engram_core::claim::ExactTimestamp::new(1_700_000_000, 0).unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        qualification.candidates().len(),
        1,
        "all exact correlated candidates get explicit checks"
    );
    assert!(qualification.candidates()[0]
        .reasons()
        .contains(&engram_validators::homewalk_demo::Reason::CandidateTypeValid));
    drop(store);
    let mut reopened = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context(),
        source_schema_registrations(),
        ingest_assertion_policy(actors[0], actors[1], actors[2], actors[3], actors[4]),
    )
    .await
    .unwrap();
    assert!(reopened
        .resolve_reviews(
            grants[2].secret(),
            &request.encode_to_vec(),
            &review_profile()
        )
        .await
        .is_ok());
    check_other_producer(&database, &actors, &request).await;
    check_denied_review_reads(&mut reopened, &admin, &grants, &request).await;
}

async fn check_native_document_ordinals(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) {
    let original = HomewalkSourceVerification::decode(
        payloads[&request.source_verification_event_id].as_slice(),
    )
    .unwrap();
    for document_index in 0..original.documents.len() {
        let mut verification = original.clone();
        let document = &mut verification.documents[document_index];
        let selection = document.source.as_mut().unwrap();
        assert_eq!(selection.evidence_ref_ordinal, Some(0));
        // Every retained CAPTURE Event has exactly one signed reference. This
        // otherwise valid assertion names an impossible second reference.
        selection.evidence_ref_ordinal = Some(1);
        let role = document.role;
        let mut changed = request.clone();
        changed.source_verification_event_id = Uuid::now_v7().as_bytes().to_vec();
        let inner = changed.import_request.as_mut().unwrap();
        inner
            .source_event_ids
            .retain(|id| id != &request.source_verification_event_id);
        inner
            .source_event_ids
            .push(changed.source_verification_event_id.clone());
        inner.source_event_ids.sort();
        let mut changed_payloads = payloads.clone();
        changed_payloads.remove(&request.source_verification_event_id);
        changed_payloads.insert(
            changed.source_verification_event_id.clone(),
            verification.encode_to_vec(),
        );
        let command = changed.encode_to_vec();
        let decoded =
            engram_core::homewalk_ingest::decode_verified_import_request(&command).unwrap();
        assert!(engram_core::homewalk_review::correlate_reviews(
            &decoded,
            &changed_payloads,
            &review_profile()
        )
        .is_ok());
        let mut event =
            EventEnvelope::decode(signed_ingest_assertion(actors[2], "verification").as_slice())
                .unwrap();
        event.event_id = changed.source_verification_event_id;
        event.payload.as_mut().unwrap().value = verification.encode_to_vec();
        let wire = sign_synthetic_event(event, source_verification_schema_registration());
        let admitted = store
            .append_source(grants[2].secret(), CapabilityKind::Import, &wire)
            .await
            .unwrap();
        assert!(matches!(
            admitted.disposition,
            engram_hub::events::EventAppendDisposition::Accepted(_)
        ));
        assert_eq!(
            store
                .resolve_reviews(grants[2].secret(), &command, &review_profile())
                .await
                .err(),
            Some(HomewalkAdmissionError::InvalidEnvelope),
            "native document role {role} must resolve its signed ordinal"
        );
    }
}

async fn admit_review_sources(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
) {
    admit_profiled_review_sources(store, actors, grants, request, payloads, false).await;
}

pub(super) async fn admit_profiled_review_sources(
    store: &mut HomewalkAdmissionStore<'_>,
    actors: &[Uuid; 5],
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
    payloads: &std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
    mixed_profiles: bool,
) {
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
            let mut object =
                engram_core::proto::EvidenceObject::decode(payload.value.as_slice()).unwrap();
            object.evidence_id.clone_from(id);
            payload.value = object.encode_to_vec();
            event.evidence_refs = vec![engram_core::proto::EvidenceReference {
                evidence_id: id.clone(),
                channel_or_topic: "/synthetic".into(),
                ..Default::default()
            }];
        }
        let registration = *source_schema_registrations()
            .iter()
            .find(|r| r.event_type == event.event_type)
            .unwrap();
        let wire = sign_synthetic_event(event, registration);
        let kind = if index == 3 {
            CapabilityKind::Review
        } else {
            CapabilityKind::Import
        };
        if mixed_profiles && index != 0 {
            store
                .append_reviewed_source(grants[index].secret(), kind, &wire)
                .await
                .unwrap();
        } else {
            store
                .append_source(grants[index].secret(), kind, &wire)
                .await
                .unwrap();
        }
    }
}

async fn check_other_producer(
    database: &str,
    actors: &[Uuid; 5],
    request: &HomewalkVerifiedImportRequest,
) {
    let context = LocalHomewalkContext::new(
        uuid("01989abc-0000-7000-8000-000000000002"),
        uuid("01989abc-0000-7000-8000-000000000003"),
        uuid("01989abc-0000-7000-8000-000000000004"),
        "fixture",
        "different-producer",
        PrivacyClass::SiteInternal,
        &[],
    )
    .unwrap();
    let mut other = HomewalkAdmissionStore::open_local_candidate(
        database,
        context,
        source_schema_registrations(),
        ingest_assertion_policy(actors[0], actors[1], actors[2], actors[3], actors[4]),
    )
    .await
    .unwrap();
    let grant = other
        .issue(
            actors[2],
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_mins(1),
        )
        .await
        .unwrap();
    assert_eq!(
        other
            .resolve_reviews(grant.secret(), &request.encode_to_vec(), &review_profile())
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
}

async fn check_denied_review_reads(
    store: &mut HomewalkAdmissionStore<'_>,
    admin: &tokio_postgres::Client,
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
) {
    let wire = request.encode_to_vec();
    let profile = review_profile();
    let at = engram_core::claim::ExactTimestamp::new(1_700_000_000, 0).unwrap();
    assert_eq!(
        store
            .qualify_reviews(grants[1].secret(), b"malformed", &profile, at)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        store
            .resolve_reviews(grants[1].secret(), b"malformed", &profile)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        store
            .resolve_reviews(grants[2].secret(), b"malformed", &profile)
            .await
            .err(),
        Some(HomewalkAdmissionError::InvalidEnvelope)
    );
    let result = store
        .resolve_reviews(grants[2].secret(), &wire, &profile)
        .await
        .unwrap();
    let expected = engram_core::homewalk_ingest::decode_verified_import_request(&wire).unwrap();
    assert_eq!(result.request_sha256(), expected.request_sha256());
    assert_eq!(result.correlation().reviews()[0].1.decision, 4);
    assert!(result
        .correlation()
        .pending_checks()
        .contains(&engram_core::homewalk_review::PendingReviewCheck::TeachingAttestation));
    check_hidden_sources(store, admin, grants, request).await;
    // Revoking source-append credentials is not deleting source evidence.
    store.revoke(grants[0].grant_id()).await.unwrap();
    assert!(store
        .resolve_reviews(grants[2].secret(), &wire, &profile)
        .await
        .is_ok());
    expiry_during_source_read(store, admin, request).await;
    // Current caller revocation, unlike historical admission, always denies.
    store.revoke(grants[2].grant_id()).await.unwrap();
    assert_eq!(
        store
            .qualify_reviews(grants[2].secret(), &wire, &profile, at)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    assert_eq!(
        store
            .resolve_reviews(grants[2].secret(), &wire, &profile)
            .await
            .err(),
        Some(HomewalkAdmissionError::AccessDenied)
    );
    let row = admin.query_one("SELECT (SELECT count(*) FROM engram.homewalk_imports), (SELECT count(*) FROM engram.claims), (SELECT count(*) FROM engram.beliefs_current)", &[]).await.unwrap();
    for column in 0..3 {
        assert_eq!(row.get::<_, i64>(column), 0);
    }
}

async fn check_hidden_sources(
    store: &mut HomewalkAdmissionStore<'_>,
    admin: &tokio_postgres::Client,
    grants: &[engram_hub::homewalk::admission::IssuedCapability],
    request: &HomewalkVerifiedImportRequest,
) {
    let wire = request.encode_to_vec();
    let profile = review_profile();
    let at = engram_core::claim::ExactTimestamp::new(1_700_000_000, 0).unwrap();
    let batch_id = Uuid::from_slice(&request.candidate_batch_event_id).unwrap();
    let model: Uuid = admin
        .query_one(
            "SELECT source_actor_id FROM engram.events WHERE event_id=$1",
            &[&batch_id],
        )
        .await
        .unwrap()
        .get(0);
    for table in [
        "events",
        "actors",
        "homewalk_source_admissions",
        "site_event_local_policy",
    ] {
        let condition = match table {
            "actors" => format!("actor_id <> '{model}'::uuid"),
            "events" | "homewalk_source_admissions" => format!("event_id <> '{batch_id}'::uuid"),
            _ => "false".into(),
        };
        admin.batch_execute(&format!("CREATE POLICY review_test_hide ON engram.{table} AS RESTRICTIVE FOR SELECT TO engram_app USING ({condition})")).await.unwrap();
        assert_eq!(
            store
                .qualify_reviews(grants[2].secret(), &wire, &profile, at)
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied),
            "qualification hidden {table}"
        );
        assert_eq!(
            store
                .resolve_reviews(grants[2].secret(), &wire, &profile)
                .await
                .err(),
            Some(HomewalkAdmissionError::AccessDenied),
            "hidden {table}"
        );
        admin
            .batch_execute(&format!("DROP POLICY review_test_hide ON engram.{table}"))
            .await
            .unwrap();
        assert!(store
            .resolve_reviews(grants[2].secret(), &wire, &profile)
            .await
            .is_ok());
    }
}

async fn expiry_during_source_read(
    store: &mut HomewalkAdmissionStore<'_>,
    admin: &tokio_postgres::Client,
    request: &HomewalkVerifiedImportRequest,
) {
    let bridge: Uuid = admin
        .query_one(
            "SELECT source_actor_id FROM engram.events WHERE event_id=$1",
            &[&Uuid::from_slice(&request.source_verification_event_id).unwrap()],
        )
        .await
        .unwrap()
        .get(0);
    let grant = store
        .issue(
            bridge,
            SourceRole::Bridge,
            CapabilityKind::Import,
            Duration::from_millis(400),
        )
        .await
        .unwrap();
    admin.batch_execute("CREATE FUNCTION engram.review_test_barrier() RETURNS boolean LANGUAGE plpgsql VOLATILE AS $$ BEGIN PERFORM pg_advisory_xact_lock(2050501); RETURN true; END $$;
        GRANT EXECUTE ON FUNCTION engram.review_test_barrier() TO engram_app;
        CREATE POLICY review_test_wait ON engram.homewalk_source_admissions AS RESTRICTIVE FOR SELECT TO engram_app USING (engram.review_test_barrier());
        SELECT pg_advisory_lock(2050501);").await.unwrap();
    let wire = request.encode_to_vec();
    let profile = review_profile();
    let observe = async {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        loop {
            let waiting: bool = admin.query_one("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype='advisory' AND objid=2050501 AND NOT granted)", &[]).await.unwrap().get(0);
            if waiting {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "resolver never reached read barrier"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        loop {
            let expired: bool = admin.query_one("SELECT clock_timestamp() > expires_at FROM engram.homewalk_capability_grants WHERE grant_id=$1", &[&grant.grant_id()]).await.unwrap().get(0);
            if expired {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        admin
            .batch_execute("SELECT pg_advisory_unlock(2050501)")
            .await
            .unwrap();
    };
    let (result, ()) = tokio::join!(
        store.resolve_reviews(grant.secret(), &wire, &profile),
        observe
    );
    assert_eq!(result.err(), Some(HomewalkAdmissionError::AccessDenied));
    admin.batch_execute("DROP POLICY review_test_wait ON engram.homewalk_source_admissions; DROP FUNCTION engram.review_test_barrier()").await.unwrap();
}
