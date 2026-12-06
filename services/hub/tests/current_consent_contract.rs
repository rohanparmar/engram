//! Public receiving-profile conformance; parsing never enrolls authority.

use engram_hub::homewalk::consent::InstalledConsentAuthority;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const PROFILE: &[u8] = include_bytes!(
    "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/current-consent-profile.json"
);

fn rejected(value: &Value) {
    assert!(InstalledConsentAuthority::decode(&serde_json::to_vec(value).unwrap()).is_err());
}

#[test]
fn receiving_profile_preserves_exact_identity_and_closed_nested_shapes() {
    let installed = InstalledConsentAuthority::decode(PROFILE).unwrap();
    assert_eq!(
        installed.sha256().as_slice(),
        Sha256::digest(PROFILE).as_slice()
    );
    let original: Value = serde_json::from_slice(PROFILE).unwrap();
    for path in [None, Some("enrollment_key"), Some("verifier_key")] {
        let object = path
            .map_or(&original, |key| &original[key])
            .as_object()
            .unwrap();
        for field in object.keys() {
            for replacement in [None, Some(Value::Null), Some(Value::Bool(true))] {
                let mut changed = original.clone();
                let target = match path {
                    Some(key) => changed[key].as_object_mut().unwrap(),
                    None => changed.as_object_mut().unwrap(),
                };
                if let Some(value) = replacement {
                    target.insert(field.clone(), value);
                } else {
                    target.remove(field);
                }
                rejected(&changed);
            }
        }
        let mut changed = original.clone();
        let target = match path {
            Some(key) => &mut changed[key],
            None => &mut changed,
        };
        target["unknown_critical_field"] = json!("deny");
        rejected(&changed);
    }
}

#[test]
fn receiving_profile_enforces_runtime_checks_beyond_schema_shape() {
    let original: Value = serde_json::from_slice(PROFILE).unwrap();
    let mut changed = original.clone();
    changed["verifier_key"] = changed["enrollment_key"].clone();
    rejected(&changed);
    for value in ["not-a-time", "2026-02-30T00:00:00Z", "2026-01-01T00:00:00"] {
        let mut changed = original.clone();
        changed["enrollment_key"]["not_before_utc"] = json!(value);
        rejected(&changed);
    }
    let mut changed = original;
    changed["enrollment_key"]["not_after_utc"] =
        changed["enrollment_key"]["not_before_utc"].clone();
    rejected(&changed);
    let mut trailing = PROFILE.to_vec();
    trailing.push(b' ');
    let distinct = InstalledConsentAuthority::decode(&trailing).unwrap();
    assert_ne!(
        distinct.sha256(),
        InstalledConsentAuthority::decode(PROFILE).unwrap().sha256()
    );
    let closing = PROFILE.iter().rposition(|byte| *byte == b'}').unwrap();
    let mut duplicate = PROFILE[..closing].to_vec();
    duplicate.extend_from_slice(b",\"source_purpose\":\"fixture\"}");
    assert!(InstalledConsentAuthority::decode(&duplicate).is_err());
}
