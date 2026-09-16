//! Synthetic native-wire clock cases; no device or UTC qualification is claimed.

use engram_core::homewalk_native_clock::{
    decode_native_clock_mapping, NativeCaptureClock, NativeClockError,
};
use sha2::{Digest, Sha256};

const SESSION: &str =
    "hw:v2:session:11111111111111111111111111111111:22222222222222222222222222222222";
const CLOCK: &str =
    "hw:v2:stream:11111111111111111111111111111111:33333333333333333333333333333333";

fn varint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while value >= 128 {
        out.push(u8::try_from(value & 127).unwrap() | 128);
        value >>= 7;
    }
    out.push(u8::try_from(value).unwrap());
    out
}
fn integer(tag: u8, value: u64) -> Vec<u8> {
    [varint(u64::from(tag) << 3), varint(value)].concat()
}
fn bytes(tag: u8, value: &[u8]) -> Vec<u8> {
    [
        varint((u64::from(tag) << 3) | 2),
        varint(u64::try_from(value.len()).unwrap()),
        value.to_vec(),
    ]
    .concat()
}
fn text(tag: u8, value: &str) -> Vec<u8> {
    bytes(tag, value.as_bytes())
}
fn source(ticks: u64, uncertainty: Option<u64>) -> Vec<u8> {
    source_fields(ticks, uncertainty).concat()
}
fn source_fields(ticks: u64, uncertainty: Option<u64>) -> Vec<Vec<u8>> {
    let mut fields = vec![
        text(1, "2.0.0"),
        integer(2, 1),
        text(3, CLOCK),
        integer(4, 7),
        integer(5, ticks * 2),
        integer(6, 1_000),
        integer(8, 0),
    ];
    if let Some(uncertainty) = uncertainty {
        fields.push(integer(9, uncertainty));
    }
    fields
}
fn anchor(ticks: u64, session_ns: u64, uncertainty: u64) -> Vec<u8> {
    [
        bytes(1, &source(ticks, Some(100))),
        integer(2, session_ns * 2),
        integer(3, uncertainty),
    ]
    .concat()
}
fn mapping() -> Vec<u8> {
    mapping_fields().concat()
}
fn mapping_fields() -> Vec<Vec<u8>> {
    vec![
        text(1, "2.0.0"),
        text(2, SESSION),
        integer(3, 1),
        text(4, CLOCK),
        integer(5, 7),
        bytes(6, &anchor(2_000, 500_000_000, 2_000)),
        bytes(6, &anchor(3_000, 1_500_000_000, 3_000)),
        text(8, &"55".repeat(32)),
        text(9, "RESTRICTED"),
        text(10, &"77".repeat(32)),
    ]
}

#[test]
fn exact_native_mapping_yields_session_time_with_propagated_uncertainty() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    let source = source(2_250, Some(4_000));
    let time = mapping.map_source(&source, 10_000).unwrap();
    // Independent worked example: one quarter through a one-second interval.
    assert_eq!(time.session_time_ns(), 750_000_000);
    assert_eq!(time.uncertainty_ns(), 7_001);
    assert_eq!(
        time.source_wire_sha256().as_slice(),
        Sha256::digest(&source).as_slice()
    );
    assert_eq!(
        time.mapping_wire_sha256().as_slice(),
        Sha256::digest(&wire).as_slice()
    );
    assert_eq!(mapping.original_wire(), wire);
    assert_eq!(mapping.session_id(), SESSION);
    assert_eq!(mapping.mapping_receipt_sha256(), "55".repeat(32));
}

#[test]
fn retained_session_timestamp_must_match_source_map_receipt_and_conservative_bound() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    let original = source(2_250, Some(4_000));
    let fields = vec![
        text(1, "2.0.0"),
        text(2, SESSION),
        bytes(3, &original),
        integer(4, 750_000_000 * 2),
        integer(5, 9_000),
        text(6, &"55".repeat(32)),
        text(7, "RESTRICTED"),
        text(8, &"77".repeat(32)),
    ];
    let checked = mapping
        .check_session_timestamp(&fields.concat(), &original, 10_000)
        .unwrap();
    assert_eq!(checked.session_time_ns(), 750_000_000);
    // Preserve the larger original bound, rather than replace it with 7001.
    assert_eq!(checked.uncertainty_ns(), 9_000);
    for (index, replacement) in [
        (1, text(2, CLOCK)),
        (2, bytes(3, &source(2_251, Some(4_000)))),
        (3, integer(4, 750_000_001 * 2)),
        (4, integer(5, 7_000)),
        (5, text(6, &"66".repeat(32))),
        (6, text(7, "PUBLIC")),
        (7, text(8, &"88".repeat(32))),
    ] {
        let mut changed = fields.clone();
        changed[index] = replacement;
        assert_eq!(
            mapping
                .check_session_timestamp(&changed.concat(), &original, 10_000)
                .err(),
            Some(NativeClockError::SessionMismatch),
            "substitution at field index {index}"
        );
    }
    let mut absent = fields.clone();
    absent.remove(4);
    assert_eq!(
        mapping
            .check_session_timestamp(&absent.concat(), &original, 10_000)
            .err(),
        Some(NativeClockError::MissingUncertainty)
    );
    let mut unknown = fields;
    unknown[4] = integer(5, u64::MAX);
    assert_eq!(
        mapping
            .check_session_timestamp(&unknown.concat(), &original, u64::MAX)
            .err(),
        Some(NativeClockError::UnboundedUncertainty)
    );
}

#[test]
fn session_original_must_be_the_exact_acquisition_wire_not_an_equivalent_default() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    let original = source(2_250, Some(4_000));
    // Field 8 has explicit default zero in the acquisition, but is absent here.
    let original_fields = [
        text(1, "2.0.0"),
        integer(2, 1),
        text(3, CLOCK),
        integer(4, 7),
        integer(5, 4_500),
        integer(6, 1_000),
        integer(9, 4_000),
    ];
    let equivalent = original_fields.concat();
    assert_ne!(original, equivalent);
    let session = [
        text(1, "2.0.0"),
        text(2, SESSION),
        bytes(3, &equivalent),
        integer(4, 1_500_000_000),
        integer(5, 9_000),
        text(6, &"55".repeat(32)),
        text(7, "RESTRICTED"),
        text(8, &"77".repeat(32)),
    ]
    .concat();
    assert_eq!(
        mapping
            .map_source(&equivalent, 10_000)
            .unwrap()
            .session_time_ns(),
        750_000_000
    );
    assert_eq!(
        mapping
            .check_session_timestamp(&session, &original, 10_000)
            .err(),
        Some(NativeClockError::SessionMismatch)
    );
}

#[test]
fn missing_and_unbounded_uncertainty_never_become_zero_or_a_qualifying_bound() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    for (value, expected) in [
        (None, NativeClockError::MissingUncertainty),
        (Some(u64::MAX), NativeClockError::UnboundedUncertainty),
    ] {
        assert_eq!(
            mapping.map_source(&source(2_250, value), u64::MAX).err(),
            Some(expected)
        );
    }
    assert_eq!(
        mapping
            .map_source(&source(2_250, Some(0)), 3_001)
            .unwrap()
            .uncertainty_ns(),
        3_001
    );
    assert_eq!(
        mapping.map_source(&source(2_250, Some(4_000)), 7_000).err(),
        Some(NativeClockError::UncertaintyExceeded)
    );
    assert!(mapping
        .map_source(&source(2_250, Some(4_000)), 7_001)
        .is_ok());
}

#[test]
fn only_the_exact_clock_segment_timescale_and_domain_can_consume_a_map() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    for (index, replacement) in [
        (1, integer(2, 2)),
        (
            2,
            text(
                3,
                "hw:v2:stream:11111111111111111111111111111111:44444444444444444444444444444444",
            ),
        ),
        (3, integer(4, 8)),
        (5, integer(6, 1_000_000)),
    ] {
        let mut fields = source_fields(2_250, Some(0));
        fields[index] = replacement;
        assert_eq!(
            mapping.map_source(&fields.concat(), 10_000).err(),
            Some(NativeClockError::SourceMismatch)
        );
    }
    let mut fields = source_fields(2_250, Some(0));
    fields[2] = text(3, "clock:ios.device.monotonic");
    assert_eq!(
        mapping.map_source(&fields.concat(), 10_000).err(),
        Some(NativeClockError::InvalidWire)
    );
    fields = source_fields(2_250, Some(0));
    fields[0] = text(1, "1.0.0");
    assert_eq!(
        mapping.map_source(&fields.concat(), 10_000).err(),
        Some(NativeClockError::UnsupportedVersion)
    );
}

#[test]
fn full_uncertainty_interval_must_fit_without_extrapolation() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    for (ticks, uncertainty) in [
        (1_999, 0),
        (3_001, 0),
        (2_000, 1),
        (3_000, 1),
        (2_250, 250_000_001),
    ] {
        assert_eq!(
            mapping
                .map_source(&source(ticks, Some(uncertainty)), u64::MAX)
                .err(),
            Some(NativeClockError::OutsideMapping)
        );
    }
    for (ticks, expected) in [(2_000, 500_000_000), (3_000, 1_500_000_000)] {
        assert_eq!(
            mapping
                .map_source(&source(ticks, Some(0)), 10_000)
                .unwrap()
                .session_time_ns(),
            expected
        );
    }
}

#[test]
fn anchor_bounds_are_explicit_finite_and_cover_their_source_uncertainty() {
    for (uncertainty, expected) in [
        (None, NativeClockError::MissingUncertainty),
        (Some(u64::MAX), NativeClockError::UnboundedUncertainty),
        (Some(99), NativeClockError::InvalidAnchors),
    ] {
        let mut fields = mapping_fields();
        let mut first = vec![
            bytes(1, &source(2_000, Some(100))),
            integer(2, 1_000_000_000),
        ];
        if let Some(uncertainty) = uncertainty {
            first.push(integer(3, uncertainty));
        }
        fields[5] = bytes(6, &first.concat());
        let wire = fields.concat();
        assert_eq!(
            decode_native_clock_mapping(&wire, wire.len()).err(),
            Some(expected)
        );
    }
    let mut fields = mapping_fields();
    fields.swap(5, 6);
    let wire = fields.concat();
    assert_eq!(
        decode_native_clock_mapping(&wire, wire.len()).err(),
        Some(NativeClockError::InvalidAnchors)
    );
    fields = mapping_fields();
    fields[4] = integer(5, 8);
    let wire = fields.concat();
    assert_eq!(
        decode_native_clock_mapping(&wire, wire.len()).err(),
        Some(NativeClockError::SourceMismatch)
    );
}

#[test]
fn expanded_time_uses_a_conservative_bound_without_float_rounding() {
    let mut fields = mapping_fields();
    fields[6] = bytes(6, &anchor(3_000, 2_500_000_000, 3_000));
    let wire = fields.concat();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    let result = mapping
        .map_source(&source(2_250, Some(4_000)), 11_001)
        .unwrap();
    assert_eq!(result.session_time_ns(), 1_000_000_000);
    assert_eq!(result.uncertainty_ns(), 11_001);
    assert_eq!(
        mapping
            .map_source(&source(2_250, Some(4_000)), 11_000)
            .err(),
        Some(NativeClockError::UncertaintyExceeded)
    );
}

#[test]
fn native_wire_shape_is_closed_and_exact_bytes_survive_nonminimal_encoding() {
    let wire = mapping();
    assert_eq!(
        decode_native_clock_mapping(&wire, wire.len() - 1).err(),
        Some(NativeClockError::ResourceLimit)
    );
    for extra in [integer(11, 0), text(1, "2.0.0"), vec![0], vec![0xff; 11]] {
        let changed = [wire.clone(), extra].concat();
        assert!(decode_native_clock_mapping(&changed, changed.len()).is_err());
    }
    let nonminimal = [vec![0x8a, 0], wire[1..].to_vec()].concat();
    let mapping = decode_native_clock_mapping(&nonminimal, nonminimal.len()).unwrap();
    assert_eq!(mapping.original_wire(), nonminimal);
    let checked = mapping
        .map_source(&source(2_250, Some(4_000)), 7_001)
        .unwrap();
    assert_eq!(
        checked.mapping_wire_sha256().as_slice(),
        Sha256::digest(&nonminimal).as_slice()
    );
    assert_ne!(
        checked.mapping_wire_sha256().as_slice(),
        Sha256::digest(&wire).as_slice()
    );
    assert_eq!(format!("{mapping:?}"), "NativeClockMapping([REDACTED])");
    assert_eq!(format!("{checked:?}"), "NativeMappedTime([REDACTED])");
}

fn capture_header(source_uncertainty: Option<u64>, session_uncertainty: Option<u64>) -> Vec<u8> {
    let mut source = source_fields(2_250, source_uncertainty);
    source[0] = text(1, "1.0.0");
    source[2] = text(3, "clock:ios.device.monotonic");
    source[3] = integer(4, 13);
    let original = source.concat();
    let mut session = vec![
        text(1, "1.0.0"),
        text(2, SESSION),
        bytes(3, &original),
        integer(4, 1_500_000_000),
    ];
    if let Some(uncertainty) = session_uncertainty {
        session.push(integer(5, uncertainty));
    }
    session.extend([
        text(6, &"66".repeat(32)),
        text(7, "RESTRICTED"),
        text(8, &"77".repeat(32)),
    ]);
    [
        text(1, "1.0.0"),
        text(2, SESSION),
        text(3, CLOCK),
        integer(4, 0),
        bytes(5, &original),
        bytes(6, &session.concat()),
        integer(8, 4),
        text(9, &"22".repeat(32)),
        text(10, &"77".repeat(32)),
        text(11, &"77".repeat(32)),
        text(12, "APPLICABLE"),
    ]
    .concat()
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut output = String::with_capacity(bytes.len() * 2);
    for value in bytes {
        write!(&mut output, "{value:02x}").unwrap();
    }
    output
}
fn capture_binding(map: &[u8]) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "contract_version":"engram.homewalk-capture-clock-binding/v1",
        "source_profile_sha256":"88".repeat(32),
        "session_id":SESSION,
        "capture_clock_id":"clock:ios.device.monotonic",
        "capture_segment_id":"13",
        "capture_mapping_receipt_sha256":"66".repeat(32),
        "native_mapping_sha256":hex(Sha256::digest(map).as_slice()),
        "native_clock_id":CLOCK,
        "native_segment_id":"7"
    }))
    .unwrap()
}

#[test]
fn capture_clock_names_and_segments_require_an_exact_retained_correspondence() {
    let map = mapping();
    let binding = capture_binding(&map);
    let binding_hash: [u8; 32] = Sha256::digest(&binding).into();
    let owner =
        NativeCaptureClock::from_retained(&map, &binding, &binding_hash, &[0x88; 32]).unwrap();
    let header_wire = capture_header(Some(4_000), Some(9_000));
    let header = engram_core::homewalk_app_inventory::decode_app_topic_header(
        &header_wire,
        header_wire.len(),
    )
    .unwrap();
    let checked = owner.check_header(&header, 10_000).unwrap();
    assert_eq!(checked.session_time_ns(), 750_000_000);
    assert_eq!(checked.uncertainty_ns(), 9_000);
    assert_eq!(
        checked.source_wire_sha256().as_slice(),
        Sha256::digest(header.document().source_time.original_wire).as_slice()
    );
    assert_eq!(checked.correspondence_sha256(), Some(&binding_hash));
    assert_eq!(
        header.document().source_time.clock_id,
        "clock:ios.device.monotonic"
    );
    assert_eq!(header.document().source_time.segment_id, 13);
    assert_eq!(
        owner.native_mapping().mapping_receipt_sha256(),
        "55".repeat(32)
    );
    assert_eq!(
        header.document().session_time.mapping_receipt_sha256,
        "66".repeat(32)
    );
}

#[test]
fn capture_checks_preserve_absent_unbounded_and_understated_source_errors() {
    let map = mapping();
    let binding = capture_binding(&map);
    let owner = NativeCaptureClock::from_retained(
        &map,
        &binding,
        &Sha256::digest(&binding).into(),
        &[0x88; 32],
    )
    .unwrap();
    for (source, session, expected) in [
        (None, Some(9_000), NativeClockError::MissingUncertainty),
        (
            Some(u64::MAX),
            Some(u64::MAX),
            NativeClockError::UnboundedUncertainty,
        ),
        (Some(4_000), None, NativeClockError::MissingUncertainty),
        (
            Some(4_000),
            Some(u64::MAX),
            NativeClockError::UnboundedUncertainty,
        ),
        (Some(4_000), Some(7_000), NativeClockError::SessionMismatch),
        (
            Some(4_000),
            Some(10_001),
            NativeClockError::UncertaintyExceeded,
        ),
    ] {
        let wire = capture_header(source, session);
        let header =
            engram_core::homewalk_app_inventory::decode_app_topic_header(&wire, wire.len())
                .unwrap();
        assert_eq!(owner.check_header(&header, 10_000).err(), Some(expected));
    }
}

#[test]
fn correspondence_requires_exact_bytes_and_profile_and_never_grants_qualification() {
    let map = mapping();
    let binding = capture_binding(&map);
    let hash: [u8; 32] = Sha256::digest(&binding).into();
    assert_eq!(
        NativeCaptureClock::from_retained(&map, &binding, &[0; 32], &[0x88; 32]).err(),
        Some(NativeClockError::SourceMismatch)
    );
    assert_eq!(
        NativeCaptureClock::from_retained(&map, &binding, &hash, &[0x99; 32]).err(),
        Some(NativeClockError::SourceMismatch)
    );
    let changed = [binding.clone(), b" ".to_vec()].concat();
    assert_eq!(
        NativeCaptureClock::from_retained(&map, &changed, &hash, &[0x88; 32]).err(),
        Some(NativeClockError::SourceMismatch)
    );
    let mut value: serde_json::Value = serde_json::from_slice(&binding).unwrap();
    value["qualified"] = true.into();
    let changed = serde_json::to_vec(&value).unwrap();
    assert_eq!(
        NativeCaptureClock::from_retained(
            &map,
            &changed,
            &Sha256::digest(&changed).into(),
            &[0x88; 32]
        )
        .err(),
        Some(NativeClockError::InvalidWire)
    );
    for (field, changed, expected) in [
        ("session_id", CLOCK, NativeClockError::SourceMismatch),
        ("native_clock_id", SESSION, NativeClockError::SourceMismatch),
        ("native_segment_id", "8", NativeClockError::SourceMismatch),
        ("capture_segment_id", "013", NativeClockError::InvalidWire),
        (
            "capture_segment_id",
            "18446744073709551616",
            NativeClockError::InvalidWire,
        ),
    ] {
        let mut value: serde_json::Value = serde_json::from_slice(&binding).unwrap();
        value[field] = changed.into();
        let changed = serde_json::to_vec(&value).unwrap();
        assert_eq!(
            NativeCaptureClock::from_retained(
                &map,
                &changed,
                &Sha256::digest(&changed).into(),
                &[0x88; 32]
            )
            .err(),
            Some(expected)
        );
    }
}

#[test]
fn a_different_capture_tuple_or_acquisition_receipt_cannot_use_the_binding() {
    let map = mapping();
    let wire = capture_header(Some(4_000), Some(9_000));
    let header =
        engram_core::homewalk_app_inventory::decode_app_topic_header(&wire, wire.len()).unwrap();
    for (field, value) in [
        ("capture_clock_id", "clock:other".to_string()),
        ("capture_segment_id", "14".to_string()),
        ("capture_mapping_receipt_sha256", "55".repeat(32)),
    ] {
        let mut binding: serde_json::Value =
            serde_json::from_slice(&capture_binding(&map)).unwrap();
        binding[field] = value.into();
        let binding = serde_json::to_vec(&binding).unwrap();
        let owner = NativeCaptureClock::from_retained(
            &map,
            &binding,
            &Sha256::digest(&binding).into(),
            &[0x88; 32],
        )
        .unwrap();
        assert_eq!(
            owner.check_header(&header, 10_000).err(),
            Some(NativeClockError::SourceMismatch)
        );
    }
}

fn wrapped_source(ticks: u64, modulus: u64, wraps: u64, uncertainty: u64) -> Vec<u8> {
    let mut fields = source_fields(ticks, Some(uncertainty));
    fields[6] = integer(8, wraps);
    fields.push(integer(7, modulus));
    fields.concat()
}

#[test]
fn explicit_wraps_preserve_the_clock_segment_and_arithmetic_overflow_is_not_saturation() {
    let mut fields = mapping_fields();
    fields[5] = bytes(
        6,
        &[
            bytes(1, &wrapped_source(900, 1_000, 2, 0)),
            integer(2, 0),
            integer(3, 2_000),
        ]
        .concat(),
    );
    fields[6] = bytes(
        6,
        &[
            bytes(1, &wrapped_source(100, 1_000, 3, 0)),
            integer(2, 400_000_000),
            integer(3, 3_000),
        ]
        .concat(),
    );
    let wire = fields.concat();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    let value = mapping
        .map_source(&wrapped_source(25, 1_000, 3, 1_000), 4_001)
        .unwrap();
    assert_eq!(value.session_time_ns(), 125_000_000);
    assert_eq!(value.uncertainty_ns(), 4_001);
    assert_eq!(
        mapping
            .map_source(&wrapped_source(25, 1_000, 2, 1_000), 4_001)
            .err(),
        Some(NativeClockError::OutsideMapping)
    );
    assert_eq!(
        mapping
            .map_source(&wrapped_source(0, u64::MAX, u64::MAX, 0), u64::MAX)
            .err(),
        Some(NativeClockError::ArithmeticOverflow)
    );

    let mut fields = mapping_fields();
    fields[5] = bytes(6, &anchor(2_000, 500_000_000, u64::MAX - 1));
    let wire = fields.concat();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    assert_eq!(
        mapping.map_source(&source(2_250, Some(2)), u64::MAX).err(),
        Some(NativeClockError::ArithmeticOverflow)
    );
    assert_eq!(
        mapping.map_source(&source(2_250, Some(0)), u64::MAX).err(),
        Some(NativeClockError::UnboundedUncertainty)
    );
}

#[test]
fn fractional_native_interpolation_rounds_half_up_without_floats() {
    for (source_end, session_end, tick, expected) in [
        (2_003, 10, 2_001, 3),
        (2_003, 10, 2_002, 7),
        (2_002, 1, 2_001, 1),
    ] {
        let mut fields = mapping_fields();
        for (index, ticks, time) in [(5, 2_000, 0), (6, source_end, session_end)] {
            fields[index] = bytes(
                6,
                &[
                    bytes(1, &source(ticks, Some(0))),
                    integer(2, time * 2),
                    integer(3, 0),
                ]
                .concat(),
            );
        }
        let wire = fields.concat();
        let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
        let result = mapping.map_source(&source(tick, Some(0)), 1).unwrap();
        assert_eq!(result.session_time_ns(), expected);
        assert_eq!(result.uncertainty_ns(), 1);
    }
}

#[test]
fn capture_correspondence_rejects_duplicate_fields_and_oversized_input() {
    let map = mapping();
    let binding = capture_binding(&map);
    let original = std::str::from_utf8(&binding).unwrap();
    let duplicate = original
        .replacen('{', "{\"capture_segment_id\":\"13\",", 1)
        .into_bytes();
    assert_eq!(
        NativeCaptureClock::from_retained(
            &map,
            &duplicate,
            &Sha256::digest(&duplicate).into(),
            &[0x88; 32]
        )
        .err(),
        Some(NativeClockError::InvalidWire)
    );
    for value in [Vec::new(), vec![b' '; 16_385]] {
        assert_eq!(
            NativeCaptureClock::from_retained(
                &map,
                &value,
                &Sha256::digest(&value).into(),
                &[0x88; 32]
            )
            .err(),
            Some(NativeClockError::ResourceLimit)
        );
    }
}

fn wall_mapping(label: Option<&str>, leap: bool) -> Vec<u8> {
    let mut fields = mapping_fields();
    fields[2] = integer(3, 3);
    fields.push(text(7, CLOCK));
    for (index, ticks, session) in [(5, 2_000, 500_000_000), (6, 3_000, 1_500_000_000)] {
        let mut source = source_fields(ticks, Some(100));
        source[1] = integer(2, 3);
        if let Some(label) = label {
            source.push(text(10, label));
        }
        source.push(integer(11, u64::from(leap)));
        fields[index] = bytes(
            6,
            &[
                bytes(1, &source.concat()),
                integer(2, session * 2),
                integer(3, 3_000),
            ]
            .concat(),
        );
    }
    fields.concat()
}

#[test]
fn native_wall_labels_and_leap_flags_must_match_the_clock_domain() {
    let wire = mapping();
    let mapping = decode_native_clock_mapping(&wire, wire.len()).unwrap();
    for field in [text(10, "2016-12-31T23:59:59Z"), integer(11, 1)] {
        let original = [source(2_250, Some(0)), field].concat();
        assert_eq!(
            mapping.map_source(&original, 10_000).err(),
            Some(NativeClockError::InvalidWire)
        );
    }
    for (label, leap) in [
        (None, false),
        (None, true),
        (Some("2016-12-31T23:59:59Z"), true),
        (Some("2016-12-31T23:59:60+00:00"), true),
    ] {
        let wire = wall_mapping(label, leap);
        assert_eq!(
            decode_native_clock_mapping(&wire, wire.len()).err(),
            Some(NativeClockError::InvalidWire)
        );
    }
    for (label, leap) in [
        ("2016-12-31T23:59:59Z", false),
        ("2016-12-31T23:59:60.123Z", true),
    ] {
        let wire = wall_mapping(Some(label), leap);
        assert!(decode_native_clock_mapping(&wire, wire.len()).is_ok());
    }
}

#[test]
fn expanded_anchor_source_error_must_fit_the_declared_total_session_bound() {
    let mut fields = mapping_fields();
    fields[5] = bytes(6, &anchor(2_000, 500_000_000, 199));
    fields[6] = bytes(6, &anchor(3_000, 2_500_000_000, 200));
    let wire = fields.concat();
    // A twofold mapping turns the declared 100 ns source error into at least
    // 200 session ns. The first total anchor bound cannot discard that error.
    assert_eq!(
        decode_native_clock_mapping(&wire, wire.len()).err(),
        Some(NativeClockError::InvalidAnchors)
    );
    fields[5] = bytes(6, &anchor(2_000, 500_000_000, 200));
    let wire = fields.concat();
    assert!(decode_native_clock_mapping(&wire, wire.len()).is_ok());
}
