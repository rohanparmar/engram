//! Synthetic trusted configuration, never installed authority or private input.

use engram_core::proto::ArtifactVersion;
use engram_hub::homewalk::native_installation::{
    NativeInstallationError, NativeVerifierInstallation, RetainedNativeArtifact,
};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};

#[path = "homewalk_personal_installation/owner.rs"]
mod owner;

type PersonalInstaller = fn(
    RetainedNativeArtifact<'_>,
    RetainedNativeArtifact<'_>,
    RetainedNativeArtifact<'_>,
    RetainedNativeArtifact<'_>,
    usize,
) -> Result<NativeVerifierInstallation, NativeInstallationError>;

struct Fixture {
    descriptor: Value,
    verifier: Vec<u8>,
    export: Vec<u8>,
    personal: Value,
}

impl Fixture {
    fn new() -> Self {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../specs/homewalk-demo/v1/fixtures/native-installation.json"
        ))
        .unwrap();
        let mut descriptor: Value =
            serde_json::from_str(fixture["descriptor_utf8"].as_str().unwrap()).unwrap();
        descriptor["contract_version"] = "engram.homewalk-native-installation/v5".into();
        descriptor["homewalk_revision"] = "3def75fba38da3eb7006c2d34ff1dc32da73018e".into();
        descriptor["native_profile"] = "homewalk-3def75f-personal-verification/v1".into();
        descriptor["native_export_purpose"] = "EXPORT".into();
        let site = descriptor["native_site_id"]
            .as_str()
            .unwrap()
            .rsplit(':')
            .next()
            .unwrap();
        let personal = json!({
            "contract_version": "engram.homewalk-personal-device-policy/v1",
            "name": "synthetic-personal-receiving-policy", "version": "1",
            "approval_proposal_sha256": "8f9df0182ce68b25167fa00bff0097f1c20a48121165b6c13875c9d3fe91114d",
            "capture_scope": "LOCAL_IPHONE_PERSONAL_OBJECT_PLACE",
            "participant_consent": "NOT_REQUIRED", "privacy_label": "RESTRICTED",
            "retention": "UNTIL_MANUAL_DELETION", "transfer": "MANUAL_EXPORT_ONLY",
            "teaching": "HUMAN_CONFIRMATION_REQUIRED",
            "engram_tenant_id": descriptor["engram_tenant_id"],
            "engram_site_id": descriptor["engram_site_id"],
            "engram_purpose": descriptor["engram_purpose"],
            "producer_namespace": descriptor["producer_namespace"],
            "source_profile_sha256": descriptor["source_profile_sha256"],
            "controller_actor_id": "018f47a0-0000-7000-8000-000000000001",
            "native_tenant_id": descriptor["native_tenant_id"],
            "native_site_id": descriptor["native_site_id"],
            "native_operator_id": format!("hw:v2:participant:{site}:{}", "b".repeat(32)),
        });
        Self {
            descriptor,
            verifier: unhex(fixture["verifier_hex"].as_str().unwrap()),
            export: unhex(fixture["export_policy_hex"].as_str().unwrap()),
            personal,
        }
    }

    fn install(&self) -> Result<NativeVerifierInstallation, NativeInstallationError> {
        self.install_with(|_, _, _| {}, 1_048_576)
    }

    fn install_with(
        &self,
        edit: impl FnOnce(&mut Value, &mut ArtifactVersion, &mut Vec<u8>),
        maximum: usize,
    ) -> Result<NativeVerifierInstallation, NativeInstallationError> {
        self.install_profile(
            edit,
            maximum,
            NativeVerifierInstallation::from_personal_retained,
        )
    }

    fn install_profile(
        &self,
        edit: impl FnOnce(&mut Value, &mut ArtifactVersion, &mut Vec<u8>),
        maximum: usize,
        install: PersonalInstaller,
    ) -> Result<NativeVerifierInstallation, NativeInstallationError> {
        let mut personal_wire = serde_json::to_vec(&self.personal).unwrap();
        let mut personal_ref = named_reference(&self.personal, &personal_wire);
        let mut body = self.descriptor.clone();
        body["personal_policy"] = json!({
            "name": personal_ref.name, "version": personal_ref.version,
            "content_sha256": format!("{:x}", Sha256::digest(&personal_wire)),
        });
        edit(&mut body, &mut personal_ref, &mut personal_wire);
        let wire = serde_json::to_vec(&body).unwrap();
        let descriptor = named_reference(&body, &wire);
        let verifier = reference(&body["verifier_artifact"]);
        let export = reference(&body["export_policy"]);
        install(
            RetainedNativeArtifact {
                reference: &descriptor,
                bytes: &wire,
            },
            RetainedNativeArtifact {
                reference: &verifier,
                bytes: &self.verifier,
            },
            RetainedNativeArtifact {
                reference: &export,
                bytes: &self.export,
            },
            RetainedNativeArtifact {
                reference: &personal_ref,
                bytes: &personal_wire,
            },
            maximum,
        )
    }
}

fn named_reference(body: &Value, wire: &[u8]) -> ArtifactVersion {
    ArtifactVersion {
        name: body["name"].as_str().unwrap().into(),
        version: body["version"].as_str().unwrap().into(),
        content_hash: Sha256::digest(wire).to_vec(),
    }
}

fn reference(body: &Value) -> ArtifactVersion {
    ArtifactVersion {
        name: body["name"].as_str().unwrap().into(),
        version: body["version"].as_str().unwrap().into(),
        content_hash: unhex(body["content_sha256"].as_str().unwrap()),
    }
}

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn personal_installation_binds_separate_policy_without_reinterpreting_producer_artifacts() {
    let fixture = Fixture::new();
    let installed = fixture.install().unwrap();
    assert_eq!(installed.verifier_bytes(), fixture.verifier);
    assert_eq!(installed.export_policy_bytes(), fixture.export);
    let policy_wire = serde_json::to_vec(&fixture.personal).unwrap();
    assert_eq!(
        installed.personal_policy_bytes(),
        Some(policy_wire.as_slice())
    );
    assert_eq!(
        installed.personal_policy_reference(),
        Some(&named_reference(&fixture.personal, &policy_wire))
    );
    assert_eq!(
        format!("{installed:?}"),
        "NativeVerifierInstallation([REDACTED])"
    );
    for (field, value) in [
        ("contract_version", "engram.homewalk-native-installation/v4"),
        (
            "homewalk_revision",
            "2271d4846bd3dd2ddcad544d68ef7118fefadfe2",
        ),
        ("native_profile", "homewalk-2271d48-app-verification/v1"),
        ("native_export_purpose", "REVIEW"),
    ] {
        let mut other = Fixture::new();
        other.descriptor[field] = value.into();
        assert!(other.install().is_err(), "{field}");
    }
    let mut other = Fixture::new();
    other.personal["participant_consent"] = "GRANTED".into();
    assert!(other.install().is_err());
}

#[test]
fn personal_policy_scope_and_applicability_cannot_be_rebound_by_rehashing() {
    for (field, value) in [
        ("engram_tenant_id", "01900000-0000-7000-8000-00000000000a"),
        ("engram_site_id", "01900000-0000-7000-8000-00000000000b"),
        ("engram_purpose", "other-purpose"),
        ("producer_namespace", "other-producer"),
        ("source_profile_sha256", &"4".repeat(64)),
        ("native_tenant_id", "tenant:other"),
        (
            "native_site_id",
            &format!("hw:v2:site:{}:{}", "0".repeat(32), "2".repeat(32)),
        ),
        (
            "native_operator_id",
            &format!("hw:v2:participant:{}:{}", "2".repeat(32), "b".repeat(32)),
        ),
    ] {
        let mut fixture = Fixture::new();
        fixture.personal[field] = value.into();
        assert_eq!(
            fixture.install().unwrap_err(),
            NativeInstallationError::ScopeMismatch,
            "{field}"
        );
    }
    for field in [
        "contract_version",
        "approval_proposal_sha256",
        "capture_scope",
        "participant_consent",
        "privacy_label",
        "retention",
        "transfer",
        "teaching",
    ] {
        let mut fixture = Fixture::new();
        fixture.personal[field] = "unsupported".into();
        assert_eq!(
            fixture.install().unwrap_err(),
            NativeInstallationError::UnsupportedContract,
            "{field}"
        );
    }
    for (field, value) in [
        (
            "controller_actor_id",
            "01900000-0000-4000-8000-000000000001",
        ),
        ("controller_actor_id", "01900000000070008000000000000001"),
        (
            "native_operator_id",
            &format!("hw:v2:participant:{}:{}", "1".repeat(32), "0".repeat(32)),
        ),
        (
            "native_operator_id",
            &format!("hw:v2:participant:{}:{}", "1".repeat(32), "B".repeat(32)),
        ),
    ] {
        let mut fixture = Fixture::new();
        fixture.personal[field] = value.into();
        assert_eq!(
            fixture.install().unwrap_err(),
            NativeInstallationError::InvalidShape,
            "{field}"
        );
    }
}

#[test]
fn personal_configuration_rejects_missing_null_unknown_duplicate_and_hmac_fields() {
    let original = Fixture::new();
    for field in original.personal.as_object().unwrap().keys() {
        // Names are required by the trusted reference fixture helper itself;
        // remove those at the raw document seam below instead.
        if ["name", "version"].contains(&field.as_str()) {
            continue;
        }
        let mut fixture = Fixture::new();
        fixture.personal.as_object_mut().unwrap().remove(field);
        assert_eq!(
            fixture.install().unwrap_err(),
            NativeInstallationError::InvalidShape,
            "{field}"
        );
        fixture.personal[field] = Value::Null;
        assert_eq!(
            fixture.install().unwrap_err(),
            NativeInstallationError::InvalidShape,
            "{field}"
        );
    }
    for field in ["name", "version", "extra", "duplicate"] {
        let result = original.install_with(
            |body, reference, wire| {
                let mut value: Value = serde_json::from_slice(wire).unwrap();
                if field == "extra" {
                    value[field] = true.into();
                } else if field != "duplicate" {
                    value.as_object_mut().unwrap().remove(field);
                }
                *wire = serde_json::to_vec(&value).unwrap();
                if field == "duplicate" {
                    wire.splice(
                        1..1,
                        b"\"participant_consent\":\"NOT_REQUIRED\",".iter().copied(),
                    );
                }
                reference.content_hash = Sha256::digest(&*wire).to_vec();
                body["personal_policy"]["content_sha256"] =
                    format!("{:x}", Sha256::digest(&*wire)).into();
            },
            1_048_576,
        );
        assert_eq!(
            result.unwrap_err(),
            NativeInstallationError::InvalidShape,
            "{field}"
        );
    }
    for absent in [false, true] {
        let result = original.install_with(
            |body, _, _| {
                if absent {
                    body.as_object_mut().unwrap().remove("personal_policy");
                } else {
                    body["personal_policy"] = Value::Null;
                }
            },
            1_048_576,
        );
        assert_eq!(result.unwrap_err(), NativeInstallationError::InvalidShape);
    }
    let mut fixture = Fixture::new();
    fixture.descriptor["authentication"] = json!({"mode":"HMAC_SHA256_V1", "key_id":"unused"});
    assert_eq!(
        fixture.install().unwrap_err(),
        NativeInstallationError::InvalidShape
    );
}

#[test]
fn personal_policy_hash_reference_and_resource_limits_are_independent() {
    let fixture = Fixture::new();
    let corrupt = fixture.install_with(|_, _, wire| wire[0] ^= 1, 1_048_576);
    assert_eq!(corrupt.unwrap_err(), NativeInstallationError::HashMismatch);
    let wrong_ref =
        fixture.install_with(|_, reference, _| reference.name = "other".into(), 1_048_576);
    assert_eq!(
        wrong_ref.unwrap_err(),
        NativeInstallationError::ReferenceMismatch
    );
    for field in ["name", "version", "content_sha256"] {
        let result = fixture.install_with(
            |body, _, _| {
                body["personal_policy"][field] = if field == "content_sha256" {
                    "5".repeat(64)
                } else {
                    "other".into()
                }
                .into();
            },
            1_048_576,
        );
        assert_eq!(
            result.unwrap_err(),
            NativeInstallationError::ReferenceMismatch,
            "{field}"
        );
    }
    let length = serde_json::to_vec(&fixture.personal).unwrap().len();
    assert!(fixture.install_with(|_, _, _| {}, length).is_ok());
    assert_eq!(
        fixture.install_with(|_, _, _| {}, length - 1).unwrap_err(),
        NativeInstallationError::ResourceLimit
    );
    for maximum in [0, 64 * 1_048_576 + 1] {
        assert_eq!(
            fixture.install_with(|_, _, _| {}, maximum).unwrap_err(),
            NativeInstallationError::ResourceLimit
        );
    }
    for length in [0, 16_385] {
        assert_eq!(
            fixture
                .install_with(|_, _, wire| wire.resize(length, b'x'), 1_048_576)
                .unwrap_err(),
            NativeInstallationError::ResourceLimit
        );
    }
}

#[test]
fn b830_personal_installation_preserves_policy_and_rejects_mixed_provenance() {
    let mut f = Fixture::new();
    f.descriptor["contract_version"] = "engram.homewalk-native-installation/v6".into();
    f.descriptor["homewalk_revision"] = "b830c82f0c329e7ca0c84efc737ae5a42aad641d".into();
    f.descriptor["native_profile"] = "homewalk-b830c82-personal-verification/v1".into();
    let checked = f
        .install_profile(
            |_, _, _| {},
            1_048_576,
            NativeVerifierInstallation::from_personal_b830c82_retained,
        )
        .unwrap();
    assert_eq!(checked.verifier_bytes(), f.verifier);
    assert_eq!(checked.export_policy_bytes(), f.export);
    assert_eq!(
        checked.personal_policy_bytes(),
        Some(serde_json::to_vec(&f.personal).unwrap().as_slice())
    );
    assert_eq!(
        f.install().unwrap_err(),
        NativeInstallationError::UnsupportedContract
    );
    assert_eq!(
        Fixture::new()
            .install_profile(
                |_, _, _| {},
                1_048_576,
                NativeVerifierInstallation::from_personal_b830c82_retained
            )
            .unwrap_err(),
        NativeInstallationError::UnsupportedContract
    );
    for (field, value) in [
        ("contract_version", "engram.homewalk-native-installation/v5"),
        (
            "homewalk_revision",
            "3def75fba38da3eb7006c2d34ff1dc32da73018e",
        ),
        ("homewalk_revision", "92632ec"),
        (
            "native_profile",
            "homewalk-3def75f-personal-verification/v1",
        ),
    ] {
        assert_eq!(
            f.install_profile(
                |body, _, _| {
                    body[field] = value.into();
                },
                1_048_576,
                NativeVerifierInstallation::from_personal_b830c82_retained
            )
            .unwrap_err(),
            NativeInstallationError::UnsupportedContract,
            "{field}"
        );
    }
    for field in [
        "participant_consent",
        "retention",
        "transfer",
        "teaching",
        "approval_proposal_sha256",
    ] {
        let previous = f.personal[field].clone();
        f.personal[field] = "unsupported".into();
        assert_eq!(
            f.install_profile(
                |_, _, _| {},
                1_048_576,
                NativeVerifierInstallation::from_personal_b830c82_retained
            )
            .unwrap_err(),
            NativeInstallationError::UnsupportedContract,
            "{field}"
        );
        f.personal[field] = previous;
    }
}

#[test]
fn bounded_personal_installation_preserves_exact_policy_and_refuses_older_pairs() {
    let mut fixture = Fixture::new();
    fixture.descriptor["contract_version"] = "engram.homewalk-native-installation/v7".into();
    fixture.descriptor["homewalk_revision"] = "22ba9d8782713267f78d9e222faa77fe8a51889e".into();
    fixture.descriptor["native_profile"] =
        "homewalk-22ba9d8-personal-bounded-verification/v1".into();
    let install = NativeVerifierInstallation::from_personal_bounded_retained;
    let checked = fixture
        .install_profile(|_, _, _| {}, 1_048_576, install)
        .unwrap();
    assert_eq!(checked.verifier_bytes(), fixture.verifier);
    assert_eq!(checked.export_policy_bytes(), fixture.export);
    assert_eq!(
        checked.personal_policy_bytes(),
        Some(serde_json::to_vec(&fixture.personal).unwrap().as_slice())
    );
    for old in [
        NativeVerifierInstallation::from_personal_retained,
        NativeVerifierInstallation::from_personal_b830c82_retained,
    ] {
        assert_eq!(
            fixture
                .install_profile(|_, _, _| {}, 1_048_576, old)
                .unwrap_err(),
            NativeInstallationError::UnsupportedContract
        );
    }
    assert_eq!(
        Fixture::new()
            .install_profile(|_, _, _| {}, 1_048_576, install)
            .unwrap_err(),
        NativeInstallationError::UnsupportedContract
    );
    for (field, value) in [
        ("contract_version", "engram.homewalk-native-installation/v6"),
        (
            "homewalk_revision",
            "b830c82f0c329e7ca0c84efc737ae5a42aad641d",
        ),
        (
            "native_profile",
            "homewalk-b830c82-personal-verification/v1",
        ),
    ] {
        assert_eq!(
            fixture
                .install_profile(
                    |body, _, _| {
                        body[field] = value.into();
                    },
                    1_048_576,
                    install
                )
                .unwrap_err(),
            NativeInstallationError::UnsupportedContract,
            "{field}"
        );
    }
    for field in [
        "participant_consent",
        "retention",
        "transfer",
        "teaching",
        "approval_proposal_sha256",
    ] {
        let original = fixture.personal[field].clone();
        fixture.personal[field] = "unsupported".into();
        assert_eq!(
            fixture
                .install_profile(|_, _, _| {}, 1_048_576, install)
                .unwrap_err(),
            NativeInstallationError::UnsupportedContract,
            "{field}"
        );
        fixture.personal[field] = original;
    }
}
