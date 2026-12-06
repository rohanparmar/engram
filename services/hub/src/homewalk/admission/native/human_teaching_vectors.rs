//! Canonical Rust owners cross-check an independent manual byte encoder.

use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints,
    ExactTimestamp, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, StructuredValue, WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use prost::Message;
use prost_types::{value::Kind, ListValue, Struct, Value};
use sha2::{Digest, Sha256};

fn hex(bytes: impl AsRef<[u8]>) -> String {
    use std::fmt::Write as _;
    bytes.as_ref().iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn id(n: u8) -> [u8; 16] {
    let mut bytes = [0x01, 0x91, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 0];
    bytes[15] = n;
    bytes
}

fn value(input: &serde_json::Value) -> Value {
    Value {
        kind: Some(match input {
            serde_json::Value::String(text) => Kind::StringValue(text.clone()),
            serde_json::Value::Array(items) => Kind::ListValue(ListValue {
                values: items.iter().map(value).collect(),
            }),
            serde_json::Value::Object(fields) => Kind::StructValue(Struct {
                fields: fields
                    .iter()
                    .map(|(key, v)| (key.clone(), value(v)))
                    .collect(),
            }),
            _ => panic!("this immutable metadata profile uses only exact strings and containers"),
        }),
    }
}

fn candidate(metadata: StructuredValue, prior: f64) -> NewClaim {
    NewClaim::new(
        ClaimId::from_bytes(id(1)).unwrap(),
        ClaimProposition::new(
            EntityId::from_bytes(id(2)).unwrap(),
            Predicate::new("normal_location").unwrap(),
            ScalarValue::Entity(EntityId::from_bytes(id(10)).unwrap()),
            None,
        ),
        WorldValidInterval::new(
            ExactTimestamp::new(1_700_000_000, 123_456_789).unwrap(),
            Some(ExactTimestamp::new(1_700_000_060, 987_654_321).unwrap()),
        )
        .unwrap(),
        ClaimProvenance::new(
            EventId::from_bytes(id(4)).unwrap(),
            ActorId::from_bytes(id(5)).unwrap(),
            Proposer::Human(
                ProposerVersion::new("engram.native-human-normal-location-claim/v1").unwrap(),
            ),
        ),
        ClaimScope::new(
            SiteId::from_bytes(id(3)).unwrap(),
            ScopeDimensions::new(
                ScopeId::from_bytes(id(6)).unwrap(),
                None,
                None,
                None,
                None,
                None,
            ),
            ScopeValue::new("fixture").unwrap(),
            None,
            vec![],
            PrivacyClass::SensitivePersonal,
        )
        .unwrap(),
        EmbodimentConstraints::new(vec![]).unwrap(),
        None,
        Probability::new(prior).unwrap(),
        ClaimStatus::Proposed,
        metadata,
    )
    .unwrap()
}

#[test]
fn human_transformation_has_independent_exact_vectors_for_both_signed_zeros() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/engram-core/fixtures/homewalk/v1");
    let artifact = std::fs::read(root.join("native-human-source-claim-v1.json")).unwrap();
    let all: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("fixtures/native-human-source-claim-v1.json")).unwrap(),
    )
    .unwrap();
    assert!(artifact.ends_with(b"\n") && !artifact.contains(&b'\r'));
    assert_eq!(hex(Sha256::digest(&artifact)), all["artifact_sha256"]);
    let mut hashes = Vec::new();
    for vector in all["vectors"].as_array().unwrap() {
        let Kind::StructValue(metadata) = value(&vector["metadata"]).kind.unwrap() else {
            panic!()
        };
        let metadata = StructuredValue::new(metadata).unwrap();
        let wire = metadata.as_struct().encode_to_vec();
        assert_eq!(hex(&wire), vector["metadata_protobuf_hex"]);
        assert_eq!(hex(Sha256::digest(&wire)), vector["metadata_sha256"]);
        let bits = u64::from_str_radix(vector["prior_ieee754_hex"].as_str().unwrap(), 16).unwrap();
        let claim = candidate(metadata, f64::from_bits(bits));
        assert_eq!(claim.initial_confidence().get().to_bits(), bits);
        let actual = hex(claim.append_fingerprint().as_bytes());
        assert_eq!(actual, vector["append_sha256"]);
        hashes.push(actual);
    }
    assert_eq!(hashes.len(), 2);
    assert_ne!(hashes[0], hashes[1]);
}
