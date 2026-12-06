use engram_core::homewalk_ingest::{
    decode_candidate_assessment, decode_import_verification, decode_source_verification,
    decode_verified_import_request,
};
use engram_core::proto::{
    homewalk_identity_probability::Candidate, HomewalkCandidateAssessment,
    HomewalkIdentityProbability,
};
use prost::Message;
use serde::Deserialize;

use engram_core::entity::{
    ActorId, EntityError, EntityId, EventId, EvidenceSegmentId, HypothesisId, IdentityCandidate,
    IdentityCandidateProbability, IdentityHypothesis, IdentityHypothesisStatus,
    ProbabilityTolerance,
};

fn id(last: u16) -> [u8; 16] {
    let mut id = [0; 16];
    id[6] = 0x70;
    id[8] = 0x80;
    id[14..].copy_from_slice(&last.to_be_bytes());
    id
}

fn canonical_hypothesis(
    value: &HomewalkCandidateAssessment,
) -> Result<IdentityHypothesis, EntityError> {
    let candidates = value
        .identity_distribution
        .iter()
        .map(|candidate| {
            let target = match candidate.candidate.as_ref().unwrap() {
                Candidate::NewEntity(true) => IdentityCandidate::NewEntity,
                Candidate::KnownEntityId(bytes) => IdentityCandidate::Known(
                    EntityId::from_bytes(bytes.as_slice().try_into().unwrap()).unwrap(),
                ),
                Candidate::NewEntity(false) => panic!("unexpected corpus candidate"),
            };
            IdentityCandidateProbability::new(
                target,
                f64::from(candidate.probability_ppm.unwrap()) / 1_000_000.0,
            )
            .unwrap()
        })
        .collect();
    IdentityHypothesis::new(
        HypothesisId::from_bytes(id(60_000)).unwrap(),
        EventId::from_bytes(id(60_001)).unwrap(),
        EntityId::from_bytes(id(60_002)).unwrap(),
        ActorId::from_bytes(id(60_003)).unwrap(),
        IdentityHypothesisStatus::Unresolved,
        candidates,
        vec![EvidenceSegmentId::from_bytes(id(60_004)).unwrap()],
        ProbabilityTolerance::new(
            f64::from(value.probability_tolerance_ppm.unwrap()) / 1_000_000.0,
        )
        .unwrap(),
    )
}

#[test]
fn accepted_assessments_pass_unchanged_canonical_identity_mass_checks() {
    let corpus: Corpus = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    for case in corpus.cases.iter().filter(|case| case.kind == "assessment") {
        let wire = unhex(&case.wire_hex);
        if case.error.is_none() {
            let value = decode_candidate_assessment(&wire).unwrap();
            canonical_hypothesis(&value).unwrap();
        } else if case.name == "one_ppm_float_outside_tolerance" {
            let value = HomewalkCandidateAssessment::decode(wire.as_slice()).unwrap();
            assert_eq!(
                canonical_hypothesis(&value).unwrap_err(),
                EntityError::InvalidProbabilityMass
            );
            assert!(decode_candidate_assessment(&wire).is_err());
        }
    }
}

#[derive(Deserialize)]
struct Corpus {
    cases: Vec<Case>,
    pairs: Vec<Pair>,
}

#[derive(Deserialize)]
struct Pair {
    name: String,
    request_hex: String,
    verification_hex: String,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    kind: String,
    wire_hex: String,
    error: Option<String>,
    request_sha256: Option<String>,
}

fn unhex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn independently_generated_ingest_vectors_match_rust_consumer() {
    let corpus: Corpus = serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/ingest.json"
    ))
    .unwrap();
    for case in &corpus.cases {
        let wire = unhex(&case.wire_hex);
        let result = match case.kind.as_str() {
            "assessment" => decode_candidate_assessment(&wire).map(|_| ()),
            "verification" => decode_source_verification(&wire).map(|_| ()),
            "import" => decode_verified_import_request(&wire).map(|value| {
                assert_eq!(value.original_wire(), wire);
                assert_eq!(
                    value.request_sha256().as_slice(),
                    unhex(case.request_sha256.as_ref().unwrap())
                );
            }),
            _ => panic!("unknown fixture kind"),
        };
        assert_eq!(
            result.err().map(|error| error.to_string()),
            case.error,
            "{}: {}",
            case.kind,
            case.name
        );
    }
    let golden = |kind: &str| {
        unhex(
            &corpus
                .cases
                .iter()
                .find(|case| case.name == "golden" && case.kind == kind)
                .unwrap()
                .wire_hex,
        )
    };
    let request = decode_verified_import_request(&golden("import")).unwrap();
    let verification = decode_import_verification(&golden("verification"), &request).unwrap();
    assert_ne!(
        verification.manifest_self_sha256,
        verification.documents[1].exact_sha256
    );
    assert_ne!(
        verification.logical_root_sha256,
        verification.content_merkle_root_sha256
    );
    let mut changed = verification;
    changed.imported_revision = 2;
    assert!(decode_import_verification(&changed.encode_to_vec(), &request).is_err());
    for pair in &corpus.pairs {
        let request = decode_verified_import_request(&unhex(&pair.request_hex)).unwrap();
        let wire = unhex(&pair.verification_hex);
        decode_source_verification(&wire).expect("independently shape-valid assertion");
        let result = decode_import_verification(&wire, &request);
        assert_eq!(
            result.err().map(|error| error.to_string()),
            pair.error,
            "{}",
            pair.name
        );
    }
}

#[test]
fn explicit_zero_confidence_and_new_entity_are_preserved() {
    let id = vec![0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 1];
    let value = HomewalkCandidateAssessment {
        contract_version: "engram.homewalk-assessment/v1".into(),
        candidate_batch_event_id: id.clone(),
        candidate_batch_sha256: vec![0x11; 32],
        candidate_sha256: vec![0x22; 32],
        external_candidate_id: "hw:v2:candidate:synthetic-mug".into(),
        model_binding_event_id: id.clone(),
        canonical_model_id: id,
        proposer_version: "synthetic-proposer/v1".into(),
        initial_confidence_ppm: Some(0),
        calibration_status: 1,
        identity_distribution: vec![HomewalkIdentityProbability {
            candidate: Some(Candidate::NewEntity(true)),
            probability_ppm: Some(1_000_000),
        }],
        probability_tolerance_ppm: Some(0),
        ..Default::default()
    };
    assert_eq!(
        decode_candidate_assessment(&value.encode_to_vec()).unwrap(),
        value
    );
}
