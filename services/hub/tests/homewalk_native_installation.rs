use engram_core::claim::ExactTimestamp;
use engram_core::proto::ArtifactVersion;
use engram_hub::homewalk::native_installation::{
    NativeHmacSecret, NativeInstallationError, NativeVerifierInstallation, RetainedNativeArtifact,
};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../specs/homewalk-demo/v1/fixtures/native-installation.json"
    ))
    .unwrap()
}

fn hex(value: &str) -> Vec<u8> {
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn reference(value: &Value) -> ArtifactVersion {
    ArtifactVersion {
        name: value["name"].as_str().unwrap().to_owned(),
        version: value["version"].as_str().unwrap().to_owned(),
        content_hash: hex(value["content_sha256"].as_str().unwrap()),
    }
}

#[test]
fn trusted_installation_retains_opaque_native_bytes_without_interpreting_them() {
    let fixture = fixture();
    let raw = fixture["descriptor_utf8"].as_str().unwrap().as_bytes();
    let descriptor: Value = serde_json::from_slice(raw).unwrap();
    let verifier_bytes = hex(fixture["verifier_hex"].as_str().unwrap());
    let policy_bytes = hex(fixture["export_policy_hex"].as_str().unwrap());
    assert!(serde_json::from_slice::<Value>(&verifier_bytes).is_err());
    let installed = NativeVerifierInstallation::from_retained(
        RetainedNativeArtifact {
            reference: &reference(&fixture["descriptor_reference"]),
            bytes: raw,
        },
        RetainedNativeArtifact {
            reference: &reference(&descriptor["verifier_artifact"]),
            bytes: &verifier_bytes,
        },
        RetainedNativeArtifact {
            reference: &reference(&descriptor["export_policy"]),
            bytes: &policy_bytes,
        },
        None,
        64 * 1024 * 1024,
    )
    .unwrap();
    assert_eq!(installed.verifier_bytes(), verifier_bytes);
    assert_eq!(installed.export_policy_bytes(), policy_bytes);
    assert_eq!(installed.native_tenant_id(), "tenant:synthetic");
    assert_eq!(installed.native_export_purpose(), "EXPORT");
    assert_eq!(
        installed.descriptor_reference(),
        &reference(&fixture["descriptor_reference"])
    );
    assert_eq!(
        format!("{installed:?}"),
        "NativeVerifierInstallation([REDACTED])"
    );
}

fn install_case(
    case: &serde_json::Value,
) -> Result<NativeVerifierInstallation, NativeInstallationError> {
    let all = fixture();
    let raw = case["descriptor_utf8"].as_str().unwrap().as_bytes();
    let descriptor = reference(&case["descriptor_reference"]);
    let original: serde_json::Value =
        serde_json::from_str(all["descriptor_utf8"].as_str().unwrap()).unwrap();
    let verifier = hex(all["verifier_hex"].as_str().unwrap());
    let policy = hex(all["export_policy_hex"].as_str().unwrap());
    let secret = case["secret_bytes"]
        .as_u64()
        .map(|len| NativeHmacSecret::from_bytes(vec![0x61; usize::try_from(len).unwrap()]))
        .transpose()?;
    NativeVerifierInstallation::from_retained(
        RetainedNativeArtifact {
            reference: &descriptor,
            bytes: raw,
        },
        RetainedNativeArtifact {
            reference: &reference(&original["verifier_artifact"]),
            bytes: &verifier,
        },
        RetainedNativeArtifact {
            reference: &reference(&original["export_policy"]),
            bytes: &policy,
        },
        secret,
        64 * 1024 * 1024,
    )
}

#[test]
fn independently_rehashed_closed_descriptor_cases() {
    for case in fixture()["cases"].as_array().unwrap() {
        let result = install_case(case);
        assert_eq!(
            result.is_ok(),
            case["accepted"].as_bool().unwrap(),
            "case {}: {result:?}",
            case["name"]
        );
        assert!(
            !matches!(result, Err(NativeInstallationError::HashMismatch)),
            "semantic case {} must reach beyond hash checking",
            case["name"]
        );
    }
}

#[test]
fn both_opaque_artifacts_accept_the_receiver_ceiling_and_reject_one_byte_over() {
    const MAXIMUM: usize = 64 * 1024 * 1024;
    let all = fixture();
    let original: Value = serde_json::from_str(all["descriptor_utf8"].as_str().unwrap()).unwrap();
    let mut bytes = vec![0xa5; MAXIMUM];
    let hash = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    for role in ["verifier_artifact", "export_policy"] {
        let mut body = original.clone();
        body[role]["content_sha256"] = Value::String(hash.clone());
        let raw = serde_json::to_vec(&body).unwrap();
        let descriptor = ArtifactVersion {
            name: body["name"].as_str().unwrap().into(),
            version: body["version"].as_str().unwrap().into(),
            content_hash: Sha256::digest(&raw).to_vec(),
        };
        let verifier = hex(all["verifier_hex"].as_str().unwrap());
        let policy = hex(all["export_policy_hex"].as_str().unwrap());
        let invoke = |large: &[u8]| {
            NativeVerifierInstallation::from_retained(
                RetainedNativeArtifact {
                    reference: &descriptor,
                    bytes: &raw,
                },
                RetainedNativeArtifact {
                    reference: &reference(&body["verifier_artifact"]),
                    bytes: if role == "verifier_artifact" {
                        large
                    } else {
                        &verifier
                    },
                },
                RetainedNativeArtifact {
                    reference: &reference(&body["export_policy"]),
                    bytes: if role == "export_policy" {
                        large
                    } else {
                        &policy
                    },
                },
                None,
                MAXIMUM,
            )
        };
        assert!(invoke(&bytes).is_ok(), "{role} exact ceiling");
        bytes.push(0);
        assert_eq!(
            invoke(&bytes).unwrap_err(),
            NativeInstallationError::ResourceLimit,
            "{role}: resource charge precedes deliberately stale native hash"
        );
        bytes.pop();
        assert_eq!(
            invoke(&[]).unwrap_err(),
            NativeInstallationError::ResourceLimit,
            "{role} empty"
        );
    }
}

#[test]
fn installation_time_is_owner_supplied_and_half_open_to_the_nanosecond() {
    let installation = install_case(&fixture()["cases"][0]).unwrap();
    for (seconds, nanos, accepted) in [
        (1767225599, 999_999_999, false),
        (1767225600, 0, true),
        (1798761599, 999_999_999, true),
        (1798761600, 0, false),
    ] {
        assert_eq!(
            installation
                .check_installation_time(ExactTimestamp::new(seconds, nanos).unwrap())
                .is_ok(),
            accepted
        );
    }
}

#[test]
fn hash_reference_caps_and_owned_copy_are_independent() {
    let all = fixture();
    let mut raw = all["descriptor_utf8"].as_str().unwrap().as_bytes().to_vec();
    let body: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    let mut descriptor = reference(&all["descriptor_reference"]);
    let mut verifier = hex(all["verifier_hex"].as_str().unwrap());
    let policy = hex(all["export_policy_hex"].as_str().unwrap());
    let verifier_reference = reference(&body["verifier_artifact"]);
    let policy_reference = reference(&body["export_policy"]);
    let call = |raw: &[u8], desc: &ArtifactVersion, verifier: &[u8], cap| {
        NativeVerifierInstallation::from_retained(
            RetainedNativeArtifact {
                reference: desc,
                bytes: raw,
            },
            RetainedNativeArtifact {
                reference: &verifier_reference,
                bytes: verifier,
            },
            RetainedNativeArtifact {
                reference: &policy_reference,
                bytes: &policy,
            },
            None,
            cap,
        )
    };
    let installation = call(&raw, &descriptor, &verifier, policy.len()).unwrap();
    assert_eq!(
        call(&raw, &descriptor, &verifier, policy.len() - 1).unwrap_err(),
        NativeInstallationError::ResourceLimit
    );
    for cap in [0, 64 * 1024 * 1024 + 1] {
        assert_eq!(
            call(&raw, &descriptor, &verifier, cap).unwrap_err(),
            NativeInstallationError::ResourceLimit
        );
    }
    assert_eq!(
        call(&[], &descriptor, &verifier, 1024).unwrap_err(),
        NativeInstallationError::ResourceLimit
    );
    assert_eq!(
        call(&raw, &descriptor, &[], 1024).unwrap_err(),
        NativeInstallationError::ResourceLimit
    );
    descriptor.name.push('x');
    assert_eq!(
        call(&raw, &descriptor, &verifier, 1024).unwrap_err(),
        NativeInstallationError::ReferenceMismatch
    );
    descriptor = reference(&all["descriptor_reference"]);
    raw.resize(16 * 1024, b' ');
    descriptor.content_hash = Sha256::digest(&raw).to_vec();
    assert!(call(&raw, &descriptor, &verifier, 1024).is_ok());
    raw.push(b' ');
    // An oversized input is rejected before this deliberately stale digest.
    assert_eq!(
        call(&raw, &descriptor, &verifier, 1024).unwrap_err(),
        NativeInstallationError::ResourceLimit
    );
    raw.truncate(16 * 1024);
    verifier[0] ^= 1;
    assert_eq!(
        call(&raw, &descriptor, &verifier, 1024).unwrap_err(),
        NativeInstallationError::HashMismatch
    );
    raw[0] ^= 1;
    assert_eq!(
        call(&raw, &descriptor, &verifier, 1024).unwrap_err(),
        NativeInstallationError::HashMismatch
    );
    assert_eq!(
        installation.descriptor_bytes(),
        all["descriptor_utf8"].as_str().unwrap().as_bytes()
    );
    assert_ne!(installation.verifier_bytes(), verifier);
    assert_eq!(
        format!(
            "{:?}",
            NativeHmacSecret::from_bytes(vec![0x61; 32]).unwrap()
        ),
        "NativeHmacSecret([REDACTED])"
    );
}
