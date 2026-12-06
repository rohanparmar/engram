use engram_core::homewalk_native_archive::{
    decode_native_archive, NativeArchiveError as Error, NativeArchiveLimits,
};
use engram_core::homewalk_native_index::NativeIndexError;

fn decode(encoded: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = Vec::new();
    let mut bits = 0_u32;
    let mut count = 0;
    for byte in encoded.bytes().filter(|byte| *byte != b'=') {
        bits = (bits << 6)
            | u32::try_from(alphabet.iter().position(|value| *value == byte).unwrap()).unwrap();
        count += 6;
        if count >= 8 {
            count -= 8;
            output.push(u8::try_from((bits >> count) & 255).unwrap());
        }
    }
    output
}

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../crates/engram-core/fixtures/homewalk/v1/fixtures/native-archive.json"
    ))
    .unwrap()
}

fn limits() -> NativeArchiveLimits {
    NativeArchiveLimits {
        max_archive_bytes: 67_108_864,
        max_decoded_bytes: 67_108_864,
        max_members: 65_536,
    }
}

#[test]
fn native_archive_preserves_exact_stored_and_decoded_members_after_complete_verification() {
    let fixture = fixture();
    let wire = decode(fixture["archive_base64"].as_str().unwrap());
    let limits = NativeArchiveLimits {
        max_archive_bytes: wire.len(),
        max_decoded_bytes: usize::try_from(fixture["decoded_bytes"].as_u64().unwrap()).unwrap(),
        max_members: fixture["members"].as_array().unwrap().len(),
    };
    let archive = decode_native_archive(&wire, limits).unwrap();
    assert_eq!(archive.exact_bytes(), wire);
    assert_eq!(hex(archive.archive_sha256()), fixture["archive_sha256"]);
    assert_eq!(archive.members().len(), limits.max_members);
    for member in fixture["members"].as_array().unwrap() {
        let actual = archive
            .member_by_path(member["path"].as_str().unwrap())
            .unwrap();
        assert_eq!(
            actual.decoded_bytes(),
            decode(member["decoded_base64"].as_str().unwrap())
        );
        assert_eq!(
            actual.stored_bytes(),
            decode(member["stored_base64"].as_str().unwrap())
        );
        assert_eq!(format!("{actual:?}"), "NativeMember([REDACTED])");
    }
    assert_eq!(format!("{archive:?}"), "NativeArchive([REDACTED])");
    assert!(archive.member_by_path("absent").is_none());
    assert!(archive.member_by_artifact_id("absent").unwrap().is_none());
    let id = archive
        .index()
        .entries()
        .iter()
        .find_map(|entry| entry.artifact_id())
        .unwrap();
    assert_eq!(
        archive.member_by_artifact_id(id).unwrap_err(),
        Error::Index(NativeIndexError::AmbiguousArtifact)
    );
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(output, "{byte:02x}").unwrap();
        output
    })
}

#[test]
fn native_archive_rejects_independent_noncanonical_streams_and_complete_set_mismatches() {
    for case in fixture()["cases"].as_array().unwrap() {
        let wire = decode(case["archive_base64"].as_str().unwrap());
        let error =
            decode_native_archive(&wire, limits()).expect_err(case["name"].as_str().unwrap());
        if case["error"] == "Index" {
            assert!(
                matches!(error, Error::Index(_)),
                "{}: {error:?}",
                case["name"]
            );
        } else {
            assert_eq!(format!("{error:?}"), case["error"], "{}", case["name"]);
        }
    }
}

#[test]
fn native_archive_budgets_include_index_and_previously_verified_member_prefix() {
    let fixture = fixture();
    let wire = decode(fixture["archive_base64"].as_str().unwrap());
    let exact = NativeArchiveLimits {
        max_archive_bytes: wire.len(),
        max_decoded_bytes: usize::try_from(fixture["decoded_bytes"].as_u64().unwrap()).unwrap(),
        max_members: fixture["members"].as_array().unwrap().len(),
    };
    decode_native_archive(&wire, exact).unwrap();
    for changed in [
        NativeArchiveLimits {
            max_archive_bytes: exact.max_archive_bytes - 1,
            ..exact
        },
        NativeArchiveLimits {
            max_decoded_bytes: exact.max_decoded_bytes - 1,
            ..exact
        },
        NativeArchiveLimits {
            max_members: exact.max_members - 1,
            ..exact
        },
        NativeArchiveLimits {
            max_archive_bytes: 0,
            ..exact
        },
        NativeArchiveLimits {
            max_decoded_bytes: 0,
            ..exact
        },
        NativeArchiveLimits {
            max_members: 0,
            ..exact
        },
        NativeArchiveLimits {
            max_archive_bytes: 67_108_865,
            ..exact
        },
        NativeArchiveLimits {
            max_decoded_bytes: 67_108_865,
            ..exact
        },
        NativeArchiveLimits {
            max_members: 65_537,
            ..exact
        },
    ] {
        assert_eq!(
            decode_native_archive(&wire, changed).unwrap_err(),
            Error::ResourceLimit
        );
    }
    assert_eq!(
        decode_native_archive(&[], exact).unwrap_err(),
        Error::ResourceLimit
    );
}

#[test]
fn native_archive_requires_every_canonical_header_footer_byte_and_exact_eof() {
    let wire = decode(fixture()["archive_base64"].as_str().unwrap());
    let central = wire
        .windows(4)
        .position(|bytes| bytes == b"PK\x01\x02")
        .unwrap();
    for offset in (0..30)
        .chain(central..central + 46)
        .chain(wire.len() - 98..wire.len())
    {
        let mut changed = wire.clone();
        changed[offset] ^= 1;
        assert!(
            decode_native_archive(&changed, limits()).is_err(),
            "accepted changed header byte {offset}"
        );
    }
    for length in [
        1,
        29,
        30,
        central - 1,
        central + 1,
        wire.len() - 98,
        wire.len() - 1,
    ] {
        assert!(decode_native_archive(&wire[..length], limits()).is_err());
    }
    for suffix in [&b"x"[..], &wire[wire.len() - 98..]] {
        let mut changed = wire.clone();
        changed.extend_from_slice(suffix);
        assert_eq!(
            decode_native_archive(&changed, limits()).unwrap_err(),
            Error::NonCanonical
        );
    }
    let mut changed = wire.clone();
    changed.drain(wire.len() - 98..wire.len() - 22);
    assert!(
        decode_native_archive(&changed, limits()).is_err(),
        "mandatory ZIP64 omitted"
    );
}

#[test]
fn native_archive_rejects_unsafe_paths_and_later_corruption_without_exposing_members() {
    let wire = decode(fixture()["archive_base64"].as_str().unwrap());
    for byte in [b'/', b'\\', 0, 255, b'A'] {
        let mut changed = wire.clone();
        changed[30] = byte;
        assert_eq!(
            decode_native_archive(&changed, limits()).unwrap_err(),
            Error::NonCanonical
        );
    }
    let archive = decode_native_archive(&wire, limits()).unwrap();
    let member = &archive.members()[1];
    let offset = wire
        .windows(member.stored_bytes().len())
        .position(|bytes| bytes == member.stored_bytes())
        .unwrap();
    let mut changed = wire.clone();
    changed[offset] ^= 1;
    assert_eq!(
        decode_native_archive(&changed, limits()).unwrap_err(),
        Error::MemberMismatch
    );
    decode_native_archive(&wire, limits()).unwrap();
}

#[test]
fn native_archive_accepts_exact_native_archive_byte_ceiling_and_rejects_one_extra_byte() {
    let mut wire = runtime_boundary("archive");
    assert_eq!(wire.len(), 67_108_864);
    let archive = decode_native_archive(&wire, limits()).unwrap();
    assert_eq!(archive.members().len(), 4);
    assert_eq!(archive.exact_bytes().len(), 67_108_864);
    drop(archive);
    wire.push(0);
    assert_eq!(
        decode_native_archive(&wire, limits()).unwrap_err(),
        Error::ResourceLimit
    );
}

#[test]
fn native_archive_accepts_65536_members_including_index_and_rejects_65537() {
    let wire = runtime_boundary("members");
    let archive = decode_native_archive(&wire, limits()).unwrap();
    assert_eq!(archive.members().len(), 65_536);
    assert_eq!(archive.index().entries().len(), 65_535);
    drop(archive);
    drop(wire);
    // Complete independently ZIP/CRC-checked archive, not a truncated header
    // standing in for the excess member. The index declares65,536 entries.
    let wire = runtime_boundary("members-over-limit");
    assert_eq!(
        decode_native_archive(&wire, limits()).unwrap_err(),
        Error::ResourceLimit
    );
}

fn runtime_boundary(name: &str) -> Vec<u8> {
    let result = std::process::Command::new("python3")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/support/native_oracle.py"
        ))
        .args(["generate_native_archive", "--boundary", name])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("Python standard-library synthetic archive generator");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

/// Retained output of the pinned actual sealer, with synthetic producer input.
#[test]
#[ignore = "requires ENGRAM_PERSONAL_BOUNDED_EXPORT with the exact 22ba9d8 export"]
fn bounded_archive_keeps_complete_producer_members_under_separate_limits() {
    use engram_core::homewalk_native_archive::decode_bounded_native_archive;
    let export = std::path::PathBuf::from(
        std::env::var_os("ENGRAM_PERSONAL_BOUNDED_EXPORT").expect("explicit retained export path"),
    );
    let wire = std::fs::read(export.join("capture.homewalk")).unwrap();
    assert_eq!(wire.len(), 508_680_740);
    assert_eq!(
        decode_native_archive(&wire, limits()).unwrap_err(),
        Error::ResourceLimit
    );
    let selected = NativeArchiveLimits {
        max_archive_bytes: 1_073_741_824,
        max_decoded_bytes: 1_073_741_824,
        max_members: 65_536,
    };
    let archive = decode_bounded_native_archive(&wire, selected).unwrap();
    assert_eq!(
        hex(archive.archive_sha256()),
        "d633d5559cfa45ab67600edd14e32bdc80e86980bb6a56c74b882cfc8976c802"
    );
    assert_eq!(archive.members().len(), 43_613);
    assert_eq!(archive.index().entries().len(), 43_612);
    let mcap = archive.member_by_path("evidence/streams/4a927558c139511e7178ea436a1d836b56b5ef5b05285464b5904720de2516ef.mcap").unwrap();
    assert_eq!(mcap.decoded_bytes().len(), 155_779_484);
    assert_eq!(
        archive
            .members()
            .iter()
            .map(|member| member.decoded_bytes().len())
            .sum::<usize>(),
        498_039_318
    );
    assert_eq!(
        decode_bounded_native_archive(
            &wire,
            NativeArchiveLimits {
                max_archive_bytes: wire.len() - 1,
                ..selected
            }
        )
        .unwrap_err(),
        Error::ResourceLimit
    );
}

#[test]
fn bounded_archive_keeps_caller_budgets_and_all_native_corruption_refusals() {
    use engram_core::homewalk_native_archive::decode_bounded_native_archive;
    let fixture = fixture();
    let wire = decode(fixture["archive_base64"].as_str().unwrap());
    let selected = NativeArchiveLimits {
        max_archive_bytes: 1_073_741_824,
        max_decoded_bytes: 1_073_741_824,
        max_members: 65_536,
    };
    decode_bounded_native_archive(&wire, selected).unwrap();
    for changed in [
        NativeArchiveLimits {
            max_archive_bytes: 0,
            ..selected
        },
        NativeArchiveLimits {
            max_decoded_bytes: 0,
            ..selected
        },
        NativeArchiveLimits {
            max_members: 0,
            ..selected
        },
        NativeArchiveLimits {
            max_archive_bytes: 1_073_741_825,
            ..selected
        },
        NativeArchiveLimits {
            max_decoded_bytes: 1_073_741_825,
            ..selected
        },
        NativeArchiveLimits {
            max_members: 65_537,
            ..selected
        },
        NativeArchiveLimits {
            max_archive_bytes: wire.len() - 1,
            ..selected
        },
        NativeArchiveLimits {
            max_decoded_bytes: usize::try_from(fixture["decoded_bytes"].as_u64().unwrap()).unwrap()
                - 1,
            ..selected
        },
        NativeArchiveLimits {
            max_members: fixture["members"].as_array().unwrap().len() - 1,
            ..selected
        },
    ] {
        assert_eq!(
            decode_bounded_native_archive(&wire, changed).unwrap_err(),
            Error::ResourceLimit
        );
    }
    assert_eq!(
        decode_bounded_native_archive(&[], selected).unwrap_err(),
        Error::ResourceLimit
    );
    for case in fixture["cases"].as_array().unwrap() {
        let changed = decode(case["archive_base64"].as_str().unwrap());
        let error = decode_bounded_native_archive(&changed, selected)
            .expect_err(case["name"].as_str().unwrap());
        if case["error"] == "Index" {
            assert!(
                matches!(error, Error::Index(_)),
                "{}: {error:?}",
                case["name"]
            );
        } else {
            assert_eq!(format!("{error:?}"), case["error"], "{}", case["name"]);
        }
    }
}
