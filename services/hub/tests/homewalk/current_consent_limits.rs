//! Public-seam byte endpoints; synthetic raw SHA/Ed25519/head Python oracles.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use engram_hub::homewalk::consent::{ConsentError, ConsentUseRequest, InstalledConsentAuthority};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

use super::{defaults, setup};

pub fn inputs() {
    assert!(InstalledConsentAuthority::decode(&[]).is_err());
    for (maximum, valid) in [
        (0, false),
        (1, true),
        (67_108_864, true),
        (67_108_865, false),
    ] {
        let mut p = defaults::profile();
        p["maximum_corpus_bytes"] = maximum.into();
        assert_eq!(
            InstalledConsentAuthority::decode(&serde_json::to_vec(&p).unwrap()).is_ok(),
            valid
        );
    }
    let actor =
        Uuid::parse_str(defaults::profile()["receiver_actor_id"].as_str().unwrap()).unwrap();
    for (purpose, session, revision, valid) in [
        ("p".repeat(256), "s".repeat(256), u64::MAX, true),
        ("p".repeat(257), "s".repeat(256), 1, false),
        ("p".repeat(256), "s".repeat(257), 1, false),
        ("p".repeat(256), "s".repeat(256), 0, false),
        (String::new(), "s".into(), 1, false),
        ("*".into(), "s".into(), 1, false),
    ] {
        assert_eq!(
            ConsentUseRequest::new(actor, &purpose, &session, revision, [1; 32], [2; 32]).is_ok(),
            valid
        );
    }
}

pub async fn corpus() {
    let lifecycle: Value = serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-lifecycle.json"
    ))
    .unwrap();
    let expected = &lifecycle["resource_boundary"];
    let mut vectors = defaults::fixture();
    let mut body: Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let mut corpus = STANDARD
        .decode(body["corpus"]["bytes_base64"].as_str().unwrap())
        .unwrap();
    corpus.resize(
        usize::try_from(expected["exact_corpus_bytes"].as_u64().unwrap()).unwrap(),
        b' ',
    );
    assert_eq!(
        Sha256::digest(&corpus).as_slice(),
        setup::unhex(expected["corpus_sha256"].as_str().unwrap())
    );
    body["corpus"]["bytes_base64"] = STANDARD.encode(&corpus).into();
    let mut coverage: Value = serde_json::from_slice(
        &STANDARD
            .decode(body["coverage"]["bytes_base64"].as_str().unwrap())
            .unwrap(),
    )
    .unwrap();
    coverage["baseline_corpus_sha256"] = expected["corpus_sha256"].clone();
    let coverage_wire = serde_json::to_vec(&coverage).unwrap();
    assert_eq!(
        Sha256::digest(&coverage_wire).as_slice(),
        setup::unhex(expected["coverage_sha256"].as_str().unwrap())
    );
    body["coverage"]["bytes_base64"] = STANDARD.encode(coverage_wire).into();
    let (wire, signature) = defaults::sign_command(&body, "enrollment");
    assert_eq!(
        Sha256::digest(&wire).as_slice(),
        setup::unhex(expected["enrollment_sha256"].as_str().unwrap())
    );
    assert_eq!(
        signature,
        setup::unhex(expected["enrollment_signature_hex"].as_str().unwrap())
    );
    vectors["enrollment_utf8"] = String::from_utf8(wire.clone()).unwrap().into();
    let mut journal = defaults::receiver_from(defaults::PROFILE_WIRE, &vectors).await;
    let head = journal.enroll(&wire, &signature).await.unwrap();
    assert_eq!(
        head.sha256().as_slice(),
        setup::unhex(expected["enrollment_head_sha256"].as_str().unwrap())
    );
    journal
        .check_before_io(&defaults::request(&vectors, "fixture", 1))
        .await
        .unwrap();
    corpus.push(b' ');
    body["corpus"]["bytes_base64"] = STANDARD.encode(corpus).into();
    let (too_large, signed) = defaults::sign_command(&body, "enrollment");
    assert_eq!(
        journal.enroll(&too_large, &signed).await,
        Err(ConsentError::InvalidCommand)
    );
}
