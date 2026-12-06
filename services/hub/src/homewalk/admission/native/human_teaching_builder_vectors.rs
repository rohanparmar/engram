//! Pure append-content encoding only; these synthetic values confer no source use.

use super::*;
use engram_core::proto::{
    EventEnvelope, HomewalkCandidateAssessment, HomewalkCandidateReference,
    HomewalkHumanTeachingAssertion, HomewalkObservedIdentityDeclaration, HomewalkPredicateTeaching,
    HomewalkReviewReceipt, HomewalkSourceSelection, TimeInterval,
};
use prost::Message;

fn id(n: u8) -> Uuid {
    let mut bytes = [0x01, 0x91, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 0];
    bytes[15] = n;
    Uuid::from_bytes(bytes)
}

fn source(prior: f64) -> HumanTeachingSource {
    HumanTeachingSource {
        event: EventEnvelope {
            event_id: id(4).as_bytes().to_vec(),
            source_actor_id: id(5).as_bytes().to_vec(),
            ..Default::default()
        },
        wire_sha256: [0x22; 32],
        assertion: HomewalkHumanTeachingAssertion {
            initial_confidence: Some(prior),
            teaching: Some(HomewalkPredicateTeaching {
                candidate: Some(HomewalkCandidateReference {
                    source_session_id: hex(id(8).as_bytes()),
                    source_package_sha256: vec![0x33; 32],
                    imported_revision: u64::MAX,
                    candidate_batch_event_id: id(9).as_bytes().to_vec(),
                    candidate_batch_sha256: vec![0x44; 32],
                    external_candidate_id: "candidate-original".into(),
                    candidate_sha256: vec![0x55; 32],
                }),
                subject_external_id: "native-original-object".into(),
                predicate: "normal_location".into(),
                taught_value: Some(TaughtValue::CanonicalEntityId(id(10).as_bytes().to_vec())),
                world_valid_time: Some(TimeInterval {
                    start: Some(prost_types::Timestamp {
                        seconds: 1_700_000_000,
                        nanos: 123_456_789,
                    }),
                    end: Some(prost_types::Timestamp {
                        seconds: 1_700_000_060,
                        nanos: 987_654_321,
                    }),
                }),
                // Deliberately reversed: immutable metadata sorting is exercised.
                source_evidence: vec![
                    HomewalkSourceSelection {
                        event_id: id(18).as_bytes().to_vec(),
                        evidence_ref_ordinal: Some(u32::MAX),
                    },
                    HomewalkSourceSelection {
                        event_id: id(17).as_bytes().to_vec(),
                        evidence_ref_ordinal: Some(0),
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        },
    }
}

#[test]
fn actual_human_append_builder_matches_independent_signed_zero_vectors() {
    let all: serde_json::Value = serde_json::from_slice(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-human-source-claim-v1.json"
    )))
    .unwrap();
    let context = LocalHomewalkContext::new(
        id(6),
        id(3),
        id(5),
        "fixture",
        "vector",
        engram_core::proto::PrivacyClass::SensitivePersonal,
        &[],
    )
    .unwrap();
    let input = ReviewedNativeIdentity {
        declaration_id: id(11),
        declaration: HomewalkObservedIdentityDeclaration::default(),
        assessment_id: id(12),
        assessment: HomewalkCandidateAssessment::default(),
        review_id: id(13),
        review: HomewalkReviewReceipt::default(),
    };
    let mapping = HomewalkEntityMapping {
        observed_entity_id: id(2).as_bytes().to_vec(),
        identity_hypothesis_id: id(15).as_bytes().to_vec(),
        mapping_receipt_event_id: id(14).as_bytes().to_vec(),
        ..Default::default()
    };
    for vector in all["vectors"].as_array().unwrap() {
        let bits = u64::from_str_radix(vector["prior_ieee754_hex"].as_str().unwrap(), 16).unwrap();
        let source = source(f64::from_bits(bits));
        let append = HumanClaimAppend {
            context: &context,
            import_id: id(7),
            request_sha256: &[0x11; 32],
            source: &source,
            input: &input,
            mapping: &mapping,
            resolution: id(16),
        };
        let candidate = append.candidate(id(1)).unwrap();
        assert_eq!(candidate.initial_confidence().get().to_bits(), bits);
        assert_eq!(
            hex(&candidate.metadata().as_struct().encode_to_vec()),
            vector["metadata_protobuf_hex"]
        );
        assert_eq!(
            hex(candidate.append_fingerprint().as_bytes()),
            vector["append_sha256"]
        );
    }
}
