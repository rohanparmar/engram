//! Trusted local numeric configuration is exact retained data, not qualification.

use engram_core::proto::{ArtifactVersion, HomewalkArtifactReference};
use engram_hub::homewalk::admission::{MeasurementProfile, RetainedMeasurementArtifact};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const CLOCK: &[u8] = br#"{"contract_version":"engram.homewalk-clock-limits/v1","name":"clock","version":"1","maximum_uncertainty_ns":100}"#;
const FRAME: &[u8] = br#"{"contract_version":"engram.homewalk-frame-limits/v1","name":"frame","version":"1","coordinate_frame":"map","maximum_age_ns":1000000000,"up_axis":"Z"}"#;
const QUALITY: &[u8] = br#"{"contract_version":"engram.homewalk-quality-limits/v1","name":"quality","version":"1","maximum_error_m":0.05,"maximum_support_gap_m":0.02}"#;

fn reference(kind: i32, name: &str, bytes: &[u8]) -> HomewalkArtifactReference {
    HomewalkArtifactReference {
        kind,
        artifact: Some(ArtifactVersion {
            name: name.into(),
            version: "1".into(),
            content_hash: Sha256::digest(bytes).to_vec(),
        }),
        hash_profile: 1,
    }
}

fn config(
    clock: &[u8],
    frame: &[u8],
    quality: &[u8],
) -> Result<MeasurementProfile, engram_hub::homewalk::admission::HomewalkAdmissionError> {
    MeasurementProfile::from_retained(
        RetainedMeasurementArtifact {
            reference: &reference(11, "clock", clock),
            bytes: clock,
        },
        RetainedMeasurementArtifact {
            reference: &reference(12, "frame", frame),
            bytes: frame,
        },
        RetainedMeasurementArtifact {
            reference: &reference(7, "quality", quality),
            bytes: quality,
        },
        &[Uuid::now_v7()],
    )
}

#[test]
fn profiles_require_closed_exact_bytes_and_explicit_limits() {
    assert!(config(CLOCK, FRAME, QUALITY).is_ok());
    let absent = String::from_utf8(CLOCK.to_vec())
        .unwrap()
        .replace(",\"maximum_uncertainty_ns\":100", "");
    assert!(config(absent.as_bytes(), FRAME, QUALITY).is_err());
    let unknown = String::from_utf8(CLOCK.to_vec())
        .unwrap()
        .replace("100}", "100,\"qualified\":true}");
    assert!(config(unknown.as_bytes(), FRAME, QUALITY).is_err());
    let duplicate = String::from_utf8(CLOCK.to_vec())
        .unwrap()
        .replace("100}", "100,\"maximum_uncertainty_ns\":0}");
    assert!(config(duplicate.as_bytes(), FRAME, QUALITY).is_err());
    let negative = String::from_utf8(QUALITY.to_vec())
        .unwrap()
        .replace("0.05", "-0.05");
    assert!(config(CLOCK, FRAME, negative.as_bytes()).is_err());
    let unknown_version = String::from_utf8(FRAME.to_vec())
        .unwrap()
        .replace("limits/v1", "limits/v2");
    assert!(config(CLOCK, unknown_version.as_bytes(), QUALITY).is_err());
}

#[test]
fn profiles_do_not_accept_changed_bytes_or_unconfigured_service_actors() {
    let actor = Uuid::now_v7();
    let clock = reference(11, "clock", CLOCK);
    let frame = reference(12, "frame", FRAME);
    let quality = reference(7, "quality", QUALITY);
    let build = |bytes, actors: &[Uuid]| {
        MeasurementProfile::from_retained(
            RetainedMeasurementArtifact {
                reference: &clock,
                bytes,
            },
            RetainedMeasurementArtifact {
                reference: &frame,
                bytes: FRAME,
            },
            RetainedMeasurementArtifact {
                reference: &quality,
                bytes: QUALITY,
            },
            actors,
        )
    };
    assert!(build(CLOCK, &[actor]).is_ok());
    assert!(build(CLOCK, &[]).is_err());
    assert!(build(CLOCK, &[actor, actor]).is_err());
    assert!(build(CLOCK, &[Uuid::nil()]).is_err());
    let changed = [CLOCK, b" "].concat();
    assert!(build(&changed, &[actor]).is_err());
    assert!(config(&vec![b' '; 16385], FRAME, QUALITY).is_err());
}

#[test]
fn exact_profile_byte_and_numeric_boundaries_are_not_defaulted() {
    let mut padded = CLOCK.to_vec();
    padded.resize(16384, b' ');
    assert!(config(&padded, FRAME, QUALITY).is_ok());
    padded.push(b' ');
    assert!(config(&padded, FRAME, QUALITY).is_err());
    for accepted in ["0", "18446744073709551615"] {
        let bytes = String::from_utf8(CLOCK.to_vec())
            .unwrap()
            .replace("100}", &format!("{accepted}}}"));
        assert!(config(bytes.as_bytes(), FRAME, QUALITY).is_ok());
    }
    for rejected in ["-1", "18446744073709551616", "0.5", "null"] {
        let bytes = String::from_utf8(CLOCK.to_vec())
            .unwrap()
            .replace("100}", &format!("{rejected}}}"));
        assert!(config(bytes.as_bytes(), FRAME, QUALITY).is_err());
    }
}
