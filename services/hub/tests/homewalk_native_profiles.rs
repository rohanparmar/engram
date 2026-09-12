//! Synthetic configuration isolation; no installation or consent is provisioned.

use engram_core::proto::ArtifactVersion;
use engram_hub::homewalk::consent::InstalledConsentAuthority;
use engram_hub::homewalk::native_installation::{
    NativeVerifierInstallation, RetainedNativeArtifact,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn aa9_installation_uses_its_own_closed_contract_and_keeps_opaque_artifact_bindings() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/native-installation.json"
    ))
    .unwrap();
    let original: Value =
        serde_json::from_str(fixture["descriptor_utf8"].as_str().unwrap()).unwrap();
    let verifier = unhex(fixture["verifier_hex"].as_str().unwrap());
    let policy = unhex(fixture["export_policy_hex"].as_str().unwrap());
    let reference = |value: &Value| ArtifactVersion {
        name: value["name"].as_str().unwrap().into(),
        version: value["version"].as_str().unwrap().into(),
        content_hash: unhex(value["content_sha256"].as_str().unwrap()),
    };
    let verifier_reference = reference(&original["verifier_artifact"]);
    let policy_reference = reference(&original["export_policy"]);
    let install = |body: &Value, aa9: bool| {
        let wire = serde_json::to_vec(body).unwrap();
        let descriptor = ArtifactVersion {
            name: body["name"].as_str().unwrap().into(),
            version: body["version"].as_str().unwrap().into(),
            content_hash: Sha256::digest(&wire).to_vec(),
        };
        let constructor = if aa9 {
            NativeVerifierInstallation::from_aa9_retained
        } else {
            NativeVerifierInstallation::from_retained
        };
        constructor(
            RetainedNativeArtifact {
                reference: &descriptor,
                bytes: &wire,
            },
            RetainedNativeArtifact {
                reference: &verifier_reference,
                bytes: &verifier,
            },
            RetainedNativeArtifact {
                reference: &policy_reference,
                bytes: &policy,
            },
            None,
            1_048_576,
        )
    };
    assert!(install(&original, false).is_ok());
    assert!(install(&original, true).is_err());
    let mut aa9 = original.clone();
    aa9["contract_version"] = "engram.homewalk-native-installation/v2".into();
    aa9["homewalk_revision"] = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f".into();
    aa9["native_profile"] = "homewalk-aa9aad6-native-verification/v1".into();
    assert!(install(&aa9, false).is_err());
    let installed = install(&aa9, true).unwrap();
    assert_eq!(installed.verifier_bytes(), verifier);
    assert_eq!(installed.export_policy_bytes(), policy);
    for key in ["contract_version", "homewalk_revision", "native_profile"] {
        let mut mixed = aa9.clone();
        mixed[key] = original[key].clone();
        assert!(install(&mixed, true).is_err(), "{key}");
    }
    aa9["verifier_artifact"]["content_sha256"] = "00".repeat(32).into();
    assert!(install(&aa9, true).is_err());
}

#[test]
fn aa9_consent_authority_has_a_distinct_exact_hash_and_refuses_mixed_versions() {
    let original: Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"
    ))
    .unwrap();
    let old_wire = serde_json::to_vec(&original).unwrap();
    let old = InstalledConsentAuthority::decode(&old_wire).unwrap();
    assert!(InstalledConsentAuthority::decode_aa9(&old_wire).is_err());
    let mut aa9 = original.clone();
    aa9["contract_version"] = "engram.current-consent-authority/v2".into();
    aa9["native_revision"] = "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f".into();
    let wire = serde_json::to_vec(&aa9).unwrap();
    assert!(InstalledConsentAuthority::decode(&wire).is_err());
    let current = InstalledConsentAuthority::decode_aa9(&wire).unwrap();
    assert_eq!(
        current.sha256().as_slice(),
        Sha256::digest(&wire).as_slice()
    );
    assert_ne!(old.sha256(), current.sha256());
    for key in ["contract_version", "native_revision"] {
        let mut mixed = aa9.clone();
        mixed[key] = original[key].clone();
        assert!(
            InstalledConsentAuthority::decode_aa9(&serde_json::to_vec(&mixed).unwrap()).is_err()
        );
    }
}
