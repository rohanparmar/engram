//! Synthetic configuration isolation; no installation or consent is provisioned.

use engram_core::proto::ArtifactVersion;
use engram_hub::homewalk::consent::InstalledConsentAuthority;
use engram_hub::homewalk::native_installation::{
    NativeHmacSecret, NativeVerifierInstallation, RetainedNativeArtifact,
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
    for (aa9_profile, body) in [(false, &original), (true, &aa9)] {
        for reference in [Value::Null, original["export_policy"].clone()] {
            let mut mixed = body.clone();
            mixed["personal_policy"] = reference;
            assert!(install(&mixed, aa9_profile).is_err());
        }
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

#[test]
fn app_installations_require_their_exact_unsigned_profile() {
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
    let install = |body: &Value, profile: u8, hmac: bool| {
        let wire = serde_json::to_vec(body).unwrap();
        let descriptor = ArtifactVersion {
            name: body["name"].as_str().unwrap().into(),
            version: body["version"].as_str().unwrap().into(),
            content_hash: Sha256::digest(&wire).to_vec(),
        };
        let constructor = match profile {
            3 => NativeVerifierInstallation::from_app_retained,
            4 => NativeVerifierInstallation::from_app_2271d48_retained,
            _ => NativeVerifierInstallation::from_retained,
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
            hmac.then(|| NativeHmacSecret::from_bytes(vec![0x41; 32]).unwrap()),
            1_048_576,
        )
    };
    assert!(install(&original, 3, false).is_err());
    let mut app = original.clone();
    app["contract_version"] = "engram.homewalk-native-installation/v3".into();
    app["homewalk_revision"] = "8f16d1ba6fe126491ec7607e3101cafb6a4f423d".into();
    app["native_profile"] = "homewalk-8f16d1b-app-verification/v1".into();
    let installed = install(&app, 3, false).unwrap();
    assert_eq!(installed.verifier_bytes(), verifier);
    assert_eq!(installed.export_policy_bytes(), policy);
    assert!(install(&app, 1, false).is_err());
    assert!(install(&app, 3, true).is_err());
    for key in ["contract_version", "homewalk_revision", "native_profile"] {
        let mut mixed = app.clone();
        mixed[key] = original[key].clone();
        assert!(install(&mixed, 3, false).is_err());
    }
    let mut current = app.clone();
    current["contract_version"] = "engram.homewalk-native-installation/v4".into();
    current["homewalk_revision"] = "2271d4846bd3dd2ddcad544d68ef7118fefadfe2".into();
    current["native_profile"] = "homewalk-2271d48-app-verification/v1".into();
    let installed = install(&current, 4, false).unwrap();
    assert_eq!(installed.verifier_bytes(), verifier);
    assert_eq!(installed.export_policy_bytes(), policy);
    assert!(install(&current, 3, false).is_err());
    assert!(install(&app, 4, false).is_err());
    assert!(install(&current, 4, true).is_err());
    for key in ["contract_version", "homewalk_revision", "native_profile"] {
        let mut mixed = current.clone();
        mixed[key] = app[key].clone();
        assert!(install(&mixed, 4, false).is_err(), "{key}");
    }
    for (profile, body) in [(1, &original), (3, &app), (4, &current)] {
        for reference in [Value::Null, original["export_policy"].clone()] {
            let mut mixed = body.clone();
            mixed["personal_policy"] = reference;
            assert!(install(&mixed, profile, false).is_err());
        }
    }
    current["authentication"] =
        serde_json::json!({"mode":"HMAC_SHA256_V1","key_id":"synthetic-key"});
    assert!(install(&current, 4, true).is_err());
    assert!(install(&current, 4, false).is_err());
    app["authentication"] = serde_json::json!({"mode":"HMAC_SHA256_V1","key_id":"synthetic-key"});
    assert!(install(&app, 3, true).is_err());
}

#[test]
fn app_current_authorities_require_separate_hashes_and_exact_profiles() {
    let original: Value = serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"
    ))
    .unwrap();
    assert!(
        InstalledConsentAuthority::decode_app(&serde_json::to_vec(&original).unwrap()).is_err()
    );
    let mut app = original.clone();
    app["contract_version"] = "engram.current-consent-authority/v3".into();
    app["native_revision"] = "8f16d1ba6fe126491ec7607e3101cafb6a4f423d".into();
    let wire = serde_json::to_vec(&app).unwrap();
    InstalledConsentAuthority::decode_app(&wire).unwrap();
    assert!(InstalledConsentAuthority::decode(&wire).is_err());
    assert!(InstalledConsentAuthority::decode_aa9(&wire).is_err());
    for key in ["contract_version", "native_revision"] {
        let mut mixed = app.clone();
        mixed[key] = original[key].clone();
        assert!(
            InstalledConsentAuthority::decode_app(&serde_json::to_vec(&mixed).unwrap()).is_err()
        );
    }
    let mut current = app.clone();
    current["contract_version"] = "engram.current-consent-authority/v4".into();
    current["native_revision"] = "2271d4846bd3dd2ddcad544d68ef7118fefadfe2".into();
    let current_wire = serde_json::to_vec(&current).unwrap();
    let authority = InstalledConsentAuthority::decode_app_2271d48(&current_wire).unwrap();
    assert_eq!(
        authority.sha256().as_slice(),
        Sha256::digest(&current_wire).as_slice()
    );
    assert_ne!(
        authority.sha256(),
        InstalledConsentAuthority::decode_app(&wire)
            .unwrap()
            .sha256()
    );
    assert!(InstalledConsentAuthority::decode_app_2271d48(&wire).is_err());
    assert!(InstalledConsentAuthority::decode_app(&current_wire).is_err());
    assert!(InstalledConsentAuthority::decode_aa9(&current_wire).is_err());
    assert!(InstalledConsentAuthority::decode(&current_wire).is_err());
    for key in ["contract_version", "native_revision"] {
        let mut mixed = current.clone();
        mixed[key] = app[key].clone();
        assert!(
            InstalledConsentAuthority::decode_app_2271d48(&serde_json::to_vec(&mixed).unwrap())
                .is_err(),
            "{key}"
        );
    }
}
