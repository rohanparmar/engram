use engram_mcap_adapter::projection::{
    project_exact_messages, ExactMessageCoordinate, ProjectionError, ProjectionLimits,
};
use engram_mcap_adapter::{index_bytes, AdapterByteSha256, IndexLimits, RawMessageFact};
use mcap::records::MessageHeader;
use mcap::{Compression, MessageStream, WriteOptions};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const SOURCE: &[u8] = include_bytes!("../fixtures/synthetic-two-channel.mcap");
static LIVE_PROJECTION_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn exact_projection_preserves_only_selected_messages_and_definitions() {
    let source_index = index_bytes(SOURCE, Some(digest(SOURCE)), &test_index_limits())
        .expect("index source fixture");
    let projection = project_exact_messages(
        SOURCE,
        digest(SOURCE),
        &[
            coordinate(&source_index.messages[2]),
            coordinate(&source_index.messages[0]),
        ],
        &test_index_limits(),
        &ProjectionLimits {
            max_selected_messages: 2,
            max_output_bytes: 4 * 1024,
        },
    )
    .expect("project exact messages");

    let projected_messages = MessageStream::new(&projection.bytes)
        .expect("open projected MCAP")
        .collect::<Result<Vec<_>, _>>()
        .expect("read projected messages");
    let source_messages = MessageStream::new(SOURCE)
        .expect("open source MCAP")
        .collect::<Result<Vec<_>, _>>()
        .expect("read source messages");

    assert_eq!(
        projected_messages,
        vec![source_messages[0].clone(), source_messages[2].clone()]
    );
    assert!(
        projection.source_coordinates
            == vec![
                coordinate(&source_index.messages[0]),
                coordinate(&source_index.messages[2]),
            ]
    );
    assert_eq!(projection.source_byte_integrity_sha256, digest(SOURCE));
    assert_eq!(projection.byte_integrity_sha256, digest(&projection.bytes));

    let projected_index = index_bytes(
        &projection.bytes,
        Some(projection.byte_integrity_sha256),
        &test_index_limits(),
    )
    .expect("re-index projected MCAP");
    assert_eq!(projected_index.channels.len(), 1);
    assert_eq!(projected_index.channels[0].topic, "/camera/front/raw");
    assert_eq!(projected_index.schemas.len(), 1);
    assert!(!projection
        .bytes
        .windows(b"/joint_states/raw".len())
        .any(|window| window == b"/joint_states/raw"));
}

#[test]
fn projection_is_deterministic_for_coordinate_order() {
    let source_index = index_bytes(SOURCE, Some(digest(SOURCE)), &test_index_limits())
        .expect("index source fixture");
    let first = project(
        SOURCE,
        &[
            coordinate(&source_index.messages[1]),
            coordinate(&source_index.messages[0]),
        ],
    )
    .expect("project reverse coordinate order");
    let second = project(
        SOURCE,
        &[
            coordinate(&source_index.messages[0]),
            coordinate(&source_index.messages[1]),
        ],
    )
    .expect("project source coordinate order");

    assert_eq!(first.bytes, second.bytes);
    assert_eq!(first.byte_integrity_sha256, second.byte_integrity_sha256);
}

#[test]
fn projection_is_deterministic_across_multiple_schemas_and_channels() {
    let source = multi_schema_source();
    let source_index = index_bytes(&source, Some(digest(&source)), &test_index_limits())
        .expect("index multi-schema source");
    let coordinates = source_index
        .messages
        .iter()
        .rev()
        .map(coordinate)
        .collect::<Vec<_>>();
    let first = project(&source, &coordinates).expect("project multi-schema source");
    let second = project(&source, &coordinates).expect("repeat multi-schema projection");

    assert_eq!(first.bytes, second.bytes);
    assert_eq!(first.byte_integrity_sha256, second.byte_integrity_sha256);
    let projected = index_bytes(
        &first.bytes,
        Some(first.byte_integrity_sha256),
        &test_index_limits(),
    )
    .expect("index deterministic multi-schema projection");
    assert_eq!(projected.schemas.len(), 2);
    assert_eq!(projected.channels.len(), 2);
}

#[test]
fn projection_rejects_empty_duplicate_or_mismatched_coordinates() {
    let source_index = index_bytes(SOURCE, Some(digest(SOURCE)), &test_index_limits())
        .expect("index source fixture");
    assert!(matches!(
        project(SOURCE, &[]),
        Err(ProjectionError::EmptySelection)
    ));

    let selected = coordinate(&source_index.messages[0]);
    assert!(matches!(
        project(SOURCE, &[selected.clone(), selected.clone()]),
        Err(ProjectionError::DuplicateCoordinate)
    ));

    let mut wrong_payload = selected.clone();
    wrong_payload.data_byte_sha256 = AdapterByteSha256::from_bytes([0x5a; 32]);
    assert!(matches!(
        project(SOURCE, &[wrong_payload]),
        Err(ProjectionError::CoordinateMismatch)
    ));

    let mut wrong_channel_ordinal = selected;
    wrong_channel_ordinal.channel_message_ordinal = 99;
    assert!(matches!(
        project(SOURCE, &[wrong_channel_ordinal]),
        Err(ProjectionError::CoordinateMismatch)
    ));
}

#[test]
fn projection_rejects_source_substitution_and_explicit_caps() {
    let source_index = index_bytes(SOURCE, Some(digest(SOURCE)), &test_index_limits())
        .expect("index source fixture");
    let coordinates = [
        coordinate(&source_index.messages[0]),
        coordinate(&source_index.messages[1]),
    ];
    assert!(matches!(
        project_exact_messages(
            SOURCE,
            AdapterByteSha256::from_bytes([0x33; 32]),
            &coordinates[..1],
            &test_index_limits(),
            &ProjectionLimits {
                max_selected_messages: 1,
                max_output_bytes: 4 * 1024,
            },
        ),
        Err(ProjectionError::SourceRejected(
            engram_mcap_adapter::IndexError::HashMismatch
        ))
    ));
    assert!(matches!(
        project_exact_messages(
            SOURCE,
            digest(SOURCE),
            &coordinates,
            &test_index_limits(),
            &ProjectionLimits {
                max_selected_messages: 1,
                max_output_bytes: 4 * 1024,
            },
        ),
        Err(ProjectionError::SelectionLimitExceeded)
    ));
    assert!(matches!(
        project_exact_messages(
            SOURCE,
            digest(SOURCE),
            &coordinates[..1],
            &test_index_limits(),
            &ProjectionLimits {
                max_selected_messages: 1,
                max_output_bytes: 8,
            },
        ),
        Err(ProjectionError::OutputLimitExceeded)
    ));
}

#[test]
fn projection_accepts_a_chunked_source_without_changing_selected_fields() {
    let source = chunked_source();
    let source_index = index_bytes(&source, Some(digest(&source)), &test_index_limits())
        .expect("index chunked source");
    let projection = project(&source, &[coordinate(&source_index.messages[1])])
        .expect("project one chunked message");
    let message = MessageStream::new(&projection.bytes)
        .expect("open projected MCAP")
        .next()
        .expect("one projected message")
        .expect("read projected message");

    assert_eq!(message.channel.id, 41);
    assert_eq!(message.sequence, 8);
    assert_eq!(message.log_time, 200);
    assert_eq!(message.publish_time, 250);
    assert_eq!(&*message.data, b"selected-chunk-message");
    assert_eq!(projection.source_coordinates[0].message_ordinal, 1);
    assert_eq!(projection.source_coordinates[0].channel_message_ordinal, 1);
}

#[test]
#[ignore = "requires ENGRAM_TEST_RERUN_BIN pointing to official Rerun 0.36.0"]
fn projected_mcap_is_accepted_by_configured_rerun_cli() {
    let executable = std::env::var_os("ENGRAM_TEST_RERUN_BIN")
        .expect("ignored live test requires ENGRAM_TEST_RERUN_BIN");
    let source_index = index_bytes(SOURCE, Some(digest(SOURCE)), &test_index_limits())
        .expect("index source fixture");
    let projection = project(
        SOURCE,
        &[
            coordinate(&source_index.messages[0]),
            coordinate(&source_index.messages[2]),
        ],
    )
    .expect("derive exact Viewer fixture");
    let path = std::env::temp_dir().join(format!(
        "engram-rerun-projection-{}-{}.mcap",
        std::process::id(),
        LIVE_PROJECTION_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&path, &projection.bytes).expect("write derived Viewer fixture");

    let info = Command::new(&executable)
        .args(["mcap", "info"])
        .arg(&path)
        .output()
        .expect("run configured Rerun MCAP info");
    let check = Command::new(executable)
        .args(["mcap", "check", "--full"])
        .arg(&path)
        .output()
        .expect("run configured Rerun MCAP check");
    let _ = fs::remove_file(&path);

    assert!(
        info.status.success(),
        "Rerun MCAP info rejected the exact projection: {}",
        String::from_utf8_lossy(&info.stderr)
    );
    assert!(
        check.status.success(),
        "Rerun MCAP check rejected the exact projection: {}",
        String::from_utf8_lossy(&check.stderr)
    );
}

fn project(
    source: &[u8],
    coordinates: &[ExactMessageCoordinate],
) -> Result<engram_mcap_adapter::projection::ExactMcapProjection, ProjectionError> {
    project_exact_messages(
        source,
        digest(source),
        coordinates,
        &test_index_limits(),
        &ProjectionLimits {
            max_selected_messages: 16,
            max_output_bytes: 4 * 1024,
        },
    )
}

fn coordinate(message: &RawMessageFact) -> ExactMessageCoordinate {
    ExactMessageCoordinate {
        record_ordinal: message.record_ordinal,
        message_ordinal: message.message_ordinal,
        channel_message_ordinal: message.channel_message_ordinal,
        channel_id: message.channel_id,
        sequence: message.sequence,
        log_time_ns: message.log_time_ns,
        publish_time_ns: message.publish_time_ns,
        data_bytes: message.data_bytes,
        data_byte_sha256: message.data_byte_sha256,
    }
}

fn digest(bytes: &[u8]) -> AdapterByteSha256 {
    AdapterByteSha256::from_bytes(Sha256::digest(bytes).into())
}

fn test_index_limits() -> IndexLimits {
    IndexLimits {
        max_file_bytes: 1024 * 1024,
        max_record_bytes: 256 * 1024,
        max_chunks: 16,
        max_decoded_chunk_bytes: 1024 * 1024,
        max_total_decoded_chunk_bytes: 4 * 1024 * 1024,
        max_schema_records: 64,
        max_schema_bytes: 1024 * 1024,
        max_channel_records: 64,
        max_message_records: 1_000,
        max_message_bytes: 4 * 1024 * 1024,
        max_metadata_records: 64,
        max_metadata_bytes: 1024 * 1024,
        max_string_bytes: 4 * 1024,
        max_attachment_records: 16,
    }
}

fn chunked_source() -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = WriteOptions::new()
        .profile("engram-test")
        .library("projection-test")
        .use_chunks(true)
        .compression(Some(Compression::Zstd))
        .create(cursor)
        .expect("create chunked source writer");
    writer
        .add_schema_with_id(17, "engram.test.Chunked", "protobuf", b"chunked-schema")
        .expect("add schema");
    writer
        .add_channel_with_id(
            41,
            17,
            "/chunked",
            "protobuf",
            &BTreeMap::from([("frame_id".to_owned(), "robot".to_owned())]),
        )
        .expect("add channel");
    for (sequence, log_time, publish_time, data) in [
        (7, 100, 150, b"other-chunk-message".as_slice()),
        (8, 200, 250, b"selected-chunk-message".as_slice()),
        (9, 300, 350, b"last-chunk-message".as_slice()),
    ] {
        writer
            .write_to_known_channel(
                &MessageHeader {
                    channel_id: 41,
                    sequence,
                    log_time,
                    publish_time,
                },
                data,
            )
            .expect("write chunked message");
    }
    writer.finish().expect("finish chunked source");
    writer.into_inner().into_inner()
}

fn multi_schema_source() -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = WriteOptions::new()
        .profile("engram-test")
        .library("projection-test")
        .use_chunks(true)
        .compression(None)
        .create(cursor)
        .expect("create multi-schema source writer");
    for (schema_id, channel_id, topic, data) in [
        (17, 41, "/camera", b"camera-message".as_slice()),
        (18, 42, "/joints", b"joint-message".as_slice()),
    ] {
        let schema_byte = u8::try_from(schema_id).expect("fixture schema ID fits one byte");
        writer
            .add_schema_with_id(
                schema_id,
                &format!("engram.test.Schema{schema_id}"),
                "protobuf",
                &[schema_byte],
            )
            .expect("add distinct schema");
        writer
            .add_channel_with_id(channel_id, schema_id, topic, "protobuf", &BTreeMap::new())
            .expect("add distinct channel");
        writer
            .write_to_known_channel(
                &MessageHeader {
                    channel_id,
                    sequence: u32::from(channel_id),
                    log_time: u64::from(channel_id),
                    publish_time: u64::from(channel_id) + 1,
                },
                data,
            )
            .expect("write distinct message");
    }
    writer.finish().expect("finish multi-schema source");
    writer.into_inner().into_inner()
}
