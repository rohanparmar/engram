//! Independent original-wire examples for the pinned native `TopicHeader` layout.

use engram_core::homewalk_app_inventory::{decode_app_rgb_frame, decode_app_topic_header};

fn varint(mut value: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    while value >= 128 {
        bytes.push(u8::try_from(value & 127).unwrap() | 128);
        value >>= 7;
    }
    bytes.push(u8::try_from(value).unwrap());
    bytes
}
fn integer(tag: u8, value: u64) -> Vec<u8> {
    [varint(u64::from(tag) << 3), varint(value)].concat()
}
fn bytes(tag: u8, value: &[u8]) -> Vec<u8> {
    [
        varint((u64::from(tag) << 3) | 2),
        varint(value.len() as u64),
        value.to_vec(),
    ]
    .concat()
}
fn text(tag: u8, value: &str) -> Vec<u8> {
    bytes(tag, value.as_bytes())
}
const SESSION: &str =
    "hw:v2:session:11111111111111111111111111111111:22222222222222222222222222222222";
const STREAM: &str =
    "hw:v2:stream:11111111111111111111111111111111:33333333333333333333333333333333";
const FRAME: &str = "hw:v2:frame:11111111111111111111111111111111:44444444444444444444444444444444";

fn source(uncertainty: Option<u64>) -> Vec<u8> {
    let mut fields = vec![
        text(1, "1.0.0"),
        integer(2, 2),
        text(3, "clock:ios.avfoundation.presentation"),
        integer(4, 1),
        integer(5, 13),
        integer(6, 1_000_000_000),
    ]; // ZigZag13 is signed -7.
    if let Some(value) = uncertainty {
        fields.push(integer(9, value));
    }
    fields.concat()
}
fn session(original: &[u8], uncertainty: Option<u64>) -> Vec<u8> {
    let mut fields = vec![
        text(1, "1.0.0"),
        text(2, SESSION),
        bytes(3, original),
        integer(4, 10),
    ];
    if let Some(value) = uncertainty {
        fields.push(integer(5, value));
    }
    fields.extend([
        text(6, &"55".repeat(32)),
        text(7, "RESTRICTED"),
        text(8, &"77".repeat(32)),
    ]);
    fields.concat()
}
fn header(original: &[u8], mapped: &[u8]) -> Vec<Vec<u8>> {
    vec![
        text(1, "1.0.0"),
        text(2, SESSION),
        text(3, STREAM),
        integer(4, 0),
        bytes(5, original),
        bytes(6, mapped),
        text(7, FRAME),
        integer(8, 4),
        text(9, &"22".repeat(32)),
        text(10, &"55".repeat(32)),
        text(10, &"77".repeat(32)),
        text(11, &"77".repeat(32)),
        text(12, "APPLICABLE"),
    ]
}

#[test]
fn exact_header_retains_signed_ticks_unsigned_uncertainty_and_original_nested_bytes() {
    let original = source(Some(u64::MAX));
    let mapped = session(&original, Some(u64::MAX));
    let raw = header(&original, &mapped).concat();
    let checked = decode_app_topic_header(&raw, raw.len()).unwrap();
    let facts = checked.document();
    assert_eq!(facts.source_time.ticks, -7);
    assert_eq!(facts.source_time.uncertainty_ns, Some(u64::MAX));
    assert_eq!(facts.session_time.uncertainty_ns, Some(u64::MAX));
    assert_eq!(facts.session_time.time_ns, 5);
    assert_eq!(facts.producer_sequence, 0);
    assert_eq!(facts.source_time.original_wire, original);
    assert_eq!(facts.session_time.original_source_wire, original);
    assert_eq!(checked.original_wire(), raw);
    assert_eq!(format!("{checked:?}"), "AppTopicHeader([REDACTED])");

    let original = source(None);
    let raw = header(&original, &session(&original, None)).concat();
    let checked = decode_app_topic_header(&raw, raw.len()).unwrap();
    assert_eq!(checked.document().source_time.uncertainty_ns, None);
    assert_eq!(checked.document().session_time.uncertainty_ns, None);
}

#[test]
fn malformed_layout_missing_fields_and_duplicate_singulars_are_rejected() {
    let original = source(Some(u64::MAX));
    let mapped = session(&original, Some(u64::MAX));
    let fields = header(&original, &mapped);
    for index in [0, 1, 2, 3, 4, 5, 7, 8, 11, 12] {
        let mut changed = fields.clone();
        changed.remove(index);
        let raw = changed.concat();
        assert!(
            decode_app_topic_header(&raw, raw.len()).is_err(),
            "missing field index{index}"
        );
    }
    for (index, field) in fields
        .iter()
        .enumerate()
        .filter(|(i, _)| ![9, 10].contains(i))
    {
        let raw = [fields.concat(), field.clone()].concat();
        assert!(
            decode_app_topic_header(&raw, raw.len()).is_err(),
            "duplicate field index{index}"
        );
    }
    let mut no_lineage = fields.clone();
    no_lineage.drain(9..11);
    let raw = no_lineage.concat();
    assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    for extra in [
        integer(14, 0),
        bytes(14, b"unknown"),
        vec![0],
        vec![0xff; 11],
        vec![0x7a, 0xff, 0xff, 0x7f],
    ] {
        let raw = [fields.concat(), extra].concat();
        assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    }
    for changed_original in [
        [original.clone(), integer(12, 0)].concat(),
        [original.clone(), integer(6, 1)].concat(),
    ] {
        let raw = header(&changed_original, &session(&changed_original, None)).concat();
        assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    }
    for extra in [integer(9, 0), integer(4, 10)] {
        let changed_mapped = [mapped.clone(), extra].concat();
        let raw = header(&original, &changed_mapped).concat();
        assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    }
    let raw = fields.concat();
    assert!(decode_app_topic_header(&raw, 0).is_err());
    assert!(decode_app_topic_header(&raw, raw.len() - 1).is_err());
    let mut large = raw;
    large.resize(65_537, 0);
    assert!(decode_app_topic_header(&large, usize::MAX).is_err());
}

#[test]
fn original_timestamp_binding_is_byte_exact_even_for_equal_protobuf_defaults() {
    let original = source(None);
    // Explicit wrap_count zero has the same proto3 value as its absent default,
    // but this new byte sequence is not the original embedded source timestamp.
    let equivalent = [original.clone(), integer(8, 0)].concat();
    let raw = header(&original, &session(&equivalent, None)).concat();
    assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    let raw = header(&equivalent, &session(&equivalent, None)).concat();
    let checked = decode_app_topic_header(&raw, raw.len()).unwrap();
    assert_eq!(checked.document().source_time.wrap_count, Some(0));

    let mut reordered = header(&original, &session(&original, None));
    reordered.rotate_left(4);
    let raw = reordered.concat();
    assert_eq!(
        decode_app_topic_header(&raw, raw.len())
            .unwrap()
            .original_wire(),
        raw
    );
    // The native reader accepts a non-shortest key varint. No reencoding can
    // substitute for the byte identity used by the extraction witness.
    let canonical = header(&original, &session(&original, None)).concat();
    let nonminimal = [vec![0x8a, 0], canonical[1..].to_vec()].concat();
    assert_eq!(
        decode_app_topic_header(&nonminimal, nonminimal.len())
            .unwrap()
            .original_wire(),
        nonminimal
    );
}

#[test]
fn malformed_native_values_and_unsorted_lineage_do_not_become_header_facts() {
    let original = source(Some(0));
    let mapped = session(&original, Some(0));
    for (index, replacement) in [
        (0, text(1, "2.0.0")),
        (1, text(2, STREAM)),
        (2, text(3, SESSION)),
        (6, text(7, STREAM)),
        (7, integer(8, 0)),
        (7, integer(8, 5)),
        (8, text(9, &"AA".repeat(32))),
        (11, text(11, &"88".repeat(32))),
        (12, text(12, "UNKNOWN")),
        (9, text(10, &"77".repeat(32))),
        (9, bytes(10, &[0xff])),
    ] {
        let mut changed = header(&original, &mapped);
        changed[index] = replacement;
        let raw = changed.concat();
        assert!(
            decode_app_topic_header(&raw, raw.len()).is_err(),
            "changed index{index}"
        );
    }
    for extra in [
        text(13, ""),
        text(13, "spaces are not tokens"),
        text(13, &"x".repeat(129)),
    ] {
        let raw = [header(&original, &mapped).concat(), extra].concat();
        assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    }
    for extra in [integer(7, 0), integer(11, 2), text(10, "not-a-wall-time")] {
        let changed = [original.clone(), extra].concat();
        let raw = header(&changed, &session(&changed, Some(0))).concat();
        assert!(decode_app_topic_header(&raw, raw.len()).is_err());
    }
    let raw = header(&original, &mapped).concat();
    let checked = decode_app_topic_header(&raw, raw.len()).unwrap();
    assert_eq!(checked.document().source_time.uncertainty_ns, Some(0));
    assert_eq!(checked.document().session_time.uncertainty_ns, Some(0));
}

#[test]
fn signed_source_extremes_and_lineage_limits_remain_exact() {
    for (encoded, expected) in [(u64::MAX, i64::MIN), (u64::MAX - 1, i64::MAX), (0, 0)] {
        let original = [
            text(1, "1.0.0"),
            integer(2, 2),
            text(3, "clock:ios.avfoundation.presentation"),
            integer(4, 1),
            integer(5, encoded),
            integer(6, 1_000_000_000),
        ]
        .concat();
        let raw = header(&original, &session(&original, None)).concat();
        assert_eq!(
            decode_app_topic_header(&raw, raw.len())
                .unwrap()
                .document()
                .source_time
                .ticks,
            expected
        );
    }
    let original = source(None);
    let mut fields = header(&original, &session(&original, None));
    fields.drain(9..11);
    for i in 1..=128 {
        fields.push(text(10, &format!("{i:064x}")));
    }
    let raw = fields.concat();
    assert_eq!(
        decode_app_topic_header(&raw, raw.len())
            .unwrap()
            .document()
            .parent_lineage_sha256
            .len(),
        128
    );
    fields.push(text(10, &format!("{:064x}", 129)));
    let raw = fields.concat();
    assert!(decode_app_topic_header(&raw, raw.len()).is_err());
}

fn rgb_fields() -> Vec<Vec<u8>> {
    let original = source(Some(u64::MAX));
    let mapped = session(&original, Some(u64::MAX));
    vec![
        bytes(1, &header(&original, &mapped).concat()),
        bytes(2, &[integer(1, 2), integer(2, 2)].concat()),
        integer(3, 3),
        integer(4, 1),
        text(5, "RAW"),
        integer(6, 8),
        bytes(7, &(0..16).collect::<Vec<u8>>()),
        text(
            8,
            "be45cb2605bf36bebde684841a28f0fd43c69850a3dce5fedba69928ee3a8991",
        ),
    ]
}

#[test]
fn topic_message_extracts_one_original_header_without_qualifying_opaque_body() {
    use engram_core::homewalk_app_inventory::decode_app_message_header;
    let original = source(Some(u64::MAX));
    let raw_header = header(&original, &session(&original, Some(u64::MAX))).concat();
    let opaque = [
        bytes(2, b"opaque repeated body"),
        integer(3, 17),
        bytes(2, &[0xff]),
    ]
    .concat();
    for raw in [
        [bytes(1, &raw_header), opaque.clone()].concat(),
        [opaque.clone(), bytes(1, &raw_header)].concat(),
    ] {
        let parsed = decode_app_message_header(&raw, raw.len()).unwrap();
        assert_eq!(parsed.original_wire(), raw_header);
        assert_eq!(parsed.document().source_time.uncertainty_ns, Some(u64::MAX));
    }
    for raw in [
        opaque,
        integer(1, 0),
        bytes(1, b"bad header"),
        [bytes(1, &raw_header), bytes(1, &raw_header)].concat(),
        [bytes(1, &raw_header), vec![0x12, 0xff, 0xff, 0x7f]].concat(),
        [bytes(1, &raw_header), vec![0x13]].concat(),
        [bytes(1, &raw_header), vec![0]].concat(),
    ] {
        assert!(decode_app_message_header(&raw, raw.len()).is_err());
    }
    let raw = bytes(1, &raw_header);
    assert!(decode_app_message_header(&raw, raw.len() - 1).is_err());
    assert!(decode_app_message_header(&raw, 0).is_err());
}

#[test]
fn native_frame_dimensions_remain_bounded_without_claiming_depth_calibration() {
    use engram_core::homewalk_app_inventory::decode_app_frame_dimensions;
    let frame = [
        bytes(2, &[integer(1, 16), integer(2, 24)].concat()),
        bytes(5, b"opaque depth bytes"),
    ]
    .concat();
    assert_eq!(
        decode_app_frame_dimensions(&frame, frame.len()).unwrap(),
        (16, 24)
    );
    for dimensions in [
        vec![],
        integer(1, 16),
        [integer(1, 16), integer(2, 0)].concat(),
        [integer(1, 16_385), integer(2, 1)].concat(),
        [integer(1, 16_384), integer(2, 16_384)].concat(),
        [integer(1, 16), integer(2, 24), integer(2, 24)].concat(),
    ] {
        let frame = bytes(2, &dimensions);
        assert!(decode_app_frame_dimensions(&frame, frame.len()).is_err());
    }
    let duplicate = [
        frame.clone(),
        bytes(2, &[integer(1, 16), integer(2, 24)].concat()),
    ]
    .concat();
    assert!(decode_app_frame_dimensions(&duplicate, duplicate.len()).is_err());
    assert!(decode_app_frame_dimensions(&frame, frame.len() - 1).is_err());
}

#[test]
fn original_rgb_dimensions_stride_pixels_and_hash_are_checked_together() {
    let fields = rgb_fields();
    let raw = fields.concat();
    let rgb = decode_app_rgb_frame(&raw, raw.len()).unwrap();
    assert_eq!(
        (rgb.width(), rgb.height(), rgb.row_stride_bytes()),
        (2, 2, 8)
    );
    assert_eq!(rgb.pixel_format(), 3);
    assert_eq!(rgb.payload(), (0..16).collect::<Vec<u8>>());
    assert_eq!(rgb.original_wire(), raw);
    assert_eq!(
        rgb.header().document().source_time.uncertainty_ns,
        Some(u64::MAX)
    );
    assert_eq!(format!("{rgb:?}"), "AppRgbFrame([REDACTED])");
    for format in [1, 2] {
        let mut nv12 = fields.clone();
        nv12[2] = integer(3, format);
        nv12[5] = integer(6, 2);
        nv12[6] = bytes(7, &(0..6).collect::<Vec<u8>>());
        nv12[7] = text(
            8,
            "17e88db187afd62c16e5debf3e6527cd006bc012bc90b51a810cd80c2d511f43",
        );
        let raw = nv12.concat();
        assert_eq!(
            decode_app_rgb_frame(&raw, raw.len())
                .unwrap()
                .payload()
                .len(),
            6
        );
    }
}

#[test]
fn corrupt_rgb_pixels_unsupported_formats_and_oversized_layouts_are_rejected() {
    let fields = rgb_fields();
    for index in 0..fields.len() {
        let mut missing = fields.clone();
        missing.remove(index);
        let raw = missing.concat();
        assert!(
            decode_app_rgb_frame(&raw, raw.len()).is_err(),
            "missing RGB field {index}"
        );
        let raw = [fields.concat(), fields[index].clone()].concat();
        assert!(
            decode_app_rgb_frame(&raw, raw.len()).is_err(),
            "duplicate RGB field {index}"
        );
    }
    for (index, replacement) in [
        (0, integer(1, 0)),
        (0, bytes(1, b"not-a-header")),
        (1, bytes(2, &[integer(1, 0), integer(2, 2)].concat())),
        (1, bytes(2, &[integer(1, 16385), integer(2, 2)].concat())),
        (
            1,
            bytes(2, &[integer(1, 16384), integer(2, 16384)].concat()),
        ),
        (1, bytes(2, &[integer(1, u64::MAX), integer(2, 2)].concat())),
        (
            1,
            bytes(2, &[integer(1, 2), integer(1, 2), integer(2, 2)].concat()),
        ),
        (2, integer(3, 0)),
        (2, integer(3, 4)),
        (3, integer(4, 0)),
        (3, integer(4, 4)),
        (4, text(5, "JPEG")),
        (5, integer(6, 7)),
        (5, integer(6, u64::MAX)),
        (6, bytes(7, b"")),
        (6, bytes(7, &[0_u8; 16])),
        (7, text(8, &"AA".repeat(32))),
        (7, text(8, &"11".repeat(32))),
    ] {
        let mut changed = fields.clone();
        changed[index] = replacement;
        let raw = changed.concat();
        assert!(
            decode_app_rgb_frame(&raw, raw.len()).is_err(),
            "changed RGB field {index}"
        );
    }
    let raw = [fields.concat(), integer(9, 1)].concat();
    assert!(decode_app_rgb_frame(&raw, raw.len()).is_err());
    let mut padded = fields;
    padded[5] = integer(6, 12);
    padded[6] = bytes(7, &(0..24).collect::<Vec<u8>>());
    padded[7] = text(
        8,
        "1d64add2a6388367c9bc2d1f1b384b069a6ef382cdaaa89771dd103e28613a25",
    );
    let raw = padded.concat();
    assert_eq!(
        decode_app_rgb_frame(&raw, raw.len())
            .unwrap()
            .row_stride_bytes(),
        12
    );
    assert!(decode_app_rgb_frame(&raw, 0).is_err());
    assert!(decode_app_rgb_frame(&raw, raw.len() - 1).is_err());
}
