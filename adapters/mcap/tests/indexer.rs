#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use engram_mcap_adapter::{
    index_bytes, index_file, read_indexed_file, visit_indexed_messages, AdapterByteSha256,
    CorruptionKind, DefinitionKind, IndexError, IndexLimits, LimitKind, MessageVisitError,
    PathErrorKind, WholeObjectMcapIndexer,
};
use mcap::records::{MessageHeader, Metadata};
use mcap::{Compression, WriteOptions};
use sha2::{Digest, Sha256};

static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);
const PLACEHOLDER_DIGEST: AdapterByteSha256 = AdapterByteSha256::from_bytes([0; 32]);

struct TestRoot {
    path: PathBuf,
}

impl TestRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "engram-mcap-adapter-{}-{}",
            std::process::id(),
            NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).expect("create isolated test root");
        Self { path }
    }

    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.path.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::write(path, bytes).expect("write fixture");
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.path).expect("remove isolated test root");
    }
}

#[derive(Clone, Copy)]
struct FixtureOptions {
    chunks: Setting,
    summary: Setting,
    data_crc: Setting,
    summary_crc: Setting,
    second_channel: Setting,
}

#[derive(Clone, Copy)]
enum Setting {
    On,
    Off,
}

impl Setting {
    const fn enabled(self) -> bool {
        matches!(self, Self::On)
    }
}

impl Default for FixtureOptions {
    fn default() -> Self {
        Self {
            chunks: Setting::On,
            summary: Setting::On,
            data_crc: Setting::On,
            summary_crc: Setting::On,
            second_channel: Setting::Off,
        }
    }
}

#[test]
fn original_message_visits_require_complete_integrity_and_preserve_exact_payloads() {
    for chunks in [Setting::Off, Setting::On] {
        let bytes = fixture(FixtureOptions {
            chunks,
            second_channel: Setting::On,
            ..FixtureOptions::default()
        });
        let mut seen = Vec::new();
        let index =
            visit_indexed_messages(&bytes, digest(&bytes), &test_limits(), |fact, payload| {
                seen.push((
                    fact.sequence,
                    fact.log_time_ns,
                    fact.publish_time_ns,
                    payload.to_vec(),
                ));
                Ok::<(), &'static str>(())
            })
            .unwrap();
        assert_eq!(index.chunk_count, u64::from(chunks.enabled()));
        assert_eq!(
            seen,
            vec![
                (
                    7,
                    9_000_000_000_000_000_123,
                    u64::MAX - 7,
                    b"first-message".to_vec()
                ),
                (8, 100, 42, b"second-message".to_vec()),
            ]
        );
        assert_eq!(index.channels.len(), 2);
        assert_eq!(index.schemas.len(), 2);
        let mut called = false;
        let wrong = visit_indexed_messages(&bytes, PLACEHOLDER_DIGEST, &test_limits(), |_, _| {
            called = true;
            Ok::<(), &'static str>(())
        });
        assert_eq!(
            wrong,
            Err(MessageVisitError::SourceRejected(IndexError::HashMismatch))
        );
        assert!(!called);
        let mut corrupt = bytes.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        assert!(
            visit_indexed_messages(&corrupt, digest(&corrupt), &test_limits(), |_, _| {
                called = true;
                Ok::<(), &'static str>(())
            })
            .is_err()
        );
        assert!(!called);
        let mut limits = test_limits();
        limits.max_message_records = 1;
        assert!(matches!(
            visit_indexed_messages(&bytes, digest(&bytes), &limits, |_, _| {
                called = true;
                Ok::<(), &'static str>(())
            }),
            Err(MessageVisitError::SourceRejected(
                IndexError::LimitExceeded(LimitKind::MessageRecords)
            ))
        ));
        assert!(!called);
        let mut seen = 0;
        let refused = visit_indexed_messages(&bytes, digest(&bytes), &test_limits(), |_, _| {
            seen += 1;
            if seen == 2 {
                Err("synthetic-parser-refusal")
            } else {
                Ok(())
            }
        });
        assert_eq!(
            refused,
            Err(MessageVisitError::VisitorRejected(
                "synthetic-parser-refusal"
            ))
        );
    }
}

#[test]
fn original_message_visits_preserve_empty_channel_definitions() {
    let mut bytes = Vec::new();
    let mut writer = WriteOptions::new()
        .compression(None)
        .create(Cursor::new(&mut bytes))
        .unwrap();
    let schema = writer
        .add_schema("engram.test.Empty", "protobuf", b"synthetic-empty-schema")
        .unwrap();
    writer
        .add_channel(
            schema,
            "/empty",
            "protobuf",
            &BTreeMap::from([("source".into(), "retained".into())]),
        )
        .unwrap();
    writer.finish().unwrap();
    drop(writer);
    let index = visit_indexed_messages(
        &bytes,
        digest(&bytes),
        &test_limits(),
        |_, _| -> Result<(), &'static str> {
            panic!("empty source must not invent messages");
        },
    )
    .unwrap();
    assert!(index.messages.is_empty());
    assert_eq!(index.schemas.len(), 1);
    assert_eq!(index.channels.len(), 1);
    assert_eq!(index.channels[0].topic, "/empty");
    assert_eq!(index.channels[0].metadata["source"], "retained");
}

#[test]
fn valid_fixture_is_deterministic_and_preserves_raw_order_and_both_clocks() {
    let root = TestRoot::new();
    let bytes = fixture(FixtureOptions::default());
    root.write("nested/session.mcap", &bytes);
    let expected = digest(&bytes);

    let first = index_file(
        &root.path,
        Path::new("nested/session.mcap"),
        Some(expected),
        &test_limits(),
    )
    .expect("index valid fixture");
    let second = index_file(
        &root.path,
        Path::new("nested/session.mcap"),
        Some(expected),
        &test_limits(),
    )
    .expect("repeat valid fixture index");
    let retained = read_indexed_file(
        &root.path,
        Path::new("nested/session.mcap"),
        Some(expected),
        &test_limits(),
    )
    .expect("retain bytes from the authenticated descriptor");

    assert_eq!(first, second);
    assert_eq!(retained.bytes(), bytes);
    assert_eq!(retained.index(), &first);
    assert_eq!(first.byte_integrity_sha256, expected);
    assert_eq!(first.file_bytes, bytes.len() as u64);
    assert_eq!(first.schemas.len(), 1);
    assert_eq!(first.channels.len(), 1);
    assert_eq!(first.metadata.len(), 1);
    assert_eq!(first.messages.len(), 2);
    assert_eq!(first.schemas[0].name, "engram.test.Sample");
    assert_eq!(first.channels[0].topic, "/camera/raw");
    assert_eq!(first.channels[0].metadata["sensor"], "camera");
    assert_eq!(first.metadata[0].fields["site"], "test-bay");
    assert!(first.schemas[0].record_ordinal < first.channels[0].record_ordinal);
    assert!(first.channels[0].record_ordinal < first.messages[0].record_ordinal);

    assert_eq!(first.messages[0].sequence, 7);
    assert_eq!(first.messages[0].message_ordinal, 0);
    assert_eq!(first.messages[0].channel_message_ordinal, 0);
    assert_eq!(first.messages[0].log_time_ns, 9_000_000_000_000_000_123);
    assert_eq!(first.messages[0].publish_time_ns, u64::MAX - 7);
    assert_eq!(first.messages[1].sequence, 8);
    assert_eq!(first.messages[1].message_ordinal, 1);
    assert_eq!(first.messages[1].channel_message_ordinal, 1);
    assert_eq!(first.messages[1].log_time_ns, 100);
    assert_eq!(first.messages[1].publish_time_ns, 42);
    assert!(first.messages[0].record_ordinal < first.messages[1].record_ordinal);
}

#[test]
fn bounded_bytes_share_file_integrity_and_indexing_semantics() {
    let bytes = fixture(FixtureOptions::default());
    let expected = digest(&bytes);

    let indexed = index_bytes(&bytes, Some(expected), &test_limits()).expect("index valid bytes");
    assert_eq!(indexed.byte_integrity_sha256, expected);
    assert_eq!(indexed.file_bytes, bytes.len() as u64);
    assert_eq!(indexed.messages.len(), 2);

    assert_eq!(
        index_bytes(
            &bytes,
            Some(AdapterByteSha256::from_bytes([0x44; 32])),
            &test_limits(),
        ),
        Err(IndexError::HashMismatch)
    );
    assert_eq!(
        index_bytes(
            &bytes,
            None,
            &IndexLimits {
                max_file_bytes: bytes.len() as u64 - 1,
                ..test_limits()
            },
        ),
        Err(IndexError::LimitExceeded(LimitKind::FileBytes))
    );
}

#[test]
fn incremental_whole_object_index_matches_the_one_shot_byte_seam() {
    let bytes = fixture(FixtureOptions::default());
    let expected = digest(&bytes);
    let file_bytes = bytes.len() as u64;
    let limits = test_limits();
    let mut indexer =
        WholeObjectMcapIndexer::new(Some(file_bytes), Some(file_bytes), expected, &limits)
            .expect("accept valid whole-object preflight");

    for chunk in bytes.chunks(7) {
        indexer.push(chunk).expect("accept bounded body chunk");
    }

    let incremental = indexer.finish().expect("finish incremental index");
    let one_shot = index_bytes(&bytes, Some(expected), &limits).expect("index one-shot bytes");
    assert_eq!(incremental, one_shot);
}

#[test]
fn incremental_whole_object_preflight_rejects_size_conflicts_and_oversize() {
    let limits = IndexLimits {
        max_file_bytes: 8,
        ..test_limits()
    };

    assert!(matches!(
        WholeObjectMcapIndexer::new(None, Some(9), PLACEHOLDER_DIGEST, &limits),
        Err(IndexError::LimitExceeded(LimitKind::FileBytes))
    ));
    assert!(matches!(
        WholeObjectMcapIndexer::new(Some(9), None, PLACEHOLDER_DIGEST, &limits),
        Err(IndexError::LimitExceeded(LimitKind::FileBytes))
    ));
    assert!(matches!(
        WholeObjectMcapIndexer::new(Some(7), Some(6), PLACEHOLDER_DIGEST, &limits),
        Err(IndexError::SizeMismatch)
    ));
}

#[test]
fn incremental_whole_object_push_rejects_cap_and_exact_size_overflow() {
    let capped_limits = IndexLimits {
        max_file_bytes: 3,
        ..test_limits()
    };
    let mut capped =
        WholeObjectMcapIndexer::new(None, None, PLACEHOLDER_DIGEST, &capped_limits).unwrap();
    capped.push(b"abc").unwrap();
    assert_eq!(
        capped.push(b"d"),
        Err(IndexError::LimitExceeded(LimitKind::FileBytes))
    );

    let exact_limits = IndexLimits {
        max_file_bytes: 4,
        ..test_limits()
    };
    for (expected, declared) in [(Some(3), None), (None, Some(3))] {
        let mut exact =
            WholeObjectMcapIndexer::new(expected, declared, PLACEHOLDER_DIGEST, &exact_limits)
                .unwrap();
        exact.push(b"ab").unwrap();
        assert_eq!(exact.push(b"cd"), Err(IndexError::SizeMismatch));
    }

    let bytes = fixture(FixtureOptions::default());
    let file_bytes = bytes.len() as u64;
    let reusable_limits = IndexLimits {
        max_file_bytes: file_bytes + 1,
        ..test_limits()
    };
    let mut reusable =
        WholeObjectMcapIndexer::new(Some(file_bytes), None, digest(&bytes), &reusable_limits)
            .unwrap();
    reusable.push(&bytes).unwrap();
    assert_eq!(reusable.push(b"x"), Err(IndexError::SizeMismatch));
    assert_eq!(reusable.finish(), Err(IndexError::SizeMismatch));
}

#[test]
fn incremental_whole_object_finish_requires_the_exact_size() {
    let bytes = fixture(FixtureOptions::default());
    let file_bytes = bytes.len() as u64;
    let expected_digest = digest(&bytes);

    for (expected, declared) in [(Some(file_bytes), None), (None, Some(file_bytes))] {
        let mut indexer =
            WholeObjectMcapIndexer::new(expected, declared, expected_digest, &test_limits())
                .unwrap();
        indexer.push(&bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(indexer.finish(), Err(IndexError::SizeMismatch));
    }

    let error = IndexError::SizeMismatch;
    assert_eq!(error.to_string(), "MCAP object byte size mismatch");
    assert_eq!(format!("{error:?}"), "SizeMismatch");
}

#[test]
fn incremental_whole_object_finish_verifies_digest_before_parsing() {
    let bytes = b"not an MCAP object";
    let file_bytes = bytes.len() as u64;
    let mut indexer = WholeObjectMcapIndexer::new(
        Some(file_bytes),
        None,
        AdapterByteSha256::from_bytes([0x44; 32]),
        &test_limits(),
    )
    .unwrap();
    indexer.push(bytes).unwrap();

    assert_eq!(indexer.finish(), Err(IndexError::HashMismatch));
}

#[test]
fn path_boundary_rejects_missing_symlink_traversal_absolute_and_non_regular_inputs() {
    use std::os::unix::fs::symlink;

    let root = TestRoot::new();
    let bytes = fixture(FixtureOptions::default());
    root.write("real/evidence.mcap", &bytes);
    symlink("real/evidence.mcap", root.path.join("final-link.mcap")).expect("create final symlink");
    symlink("real", root.path.join("parent-link")).expect("create parent symlink");
    fs::create_dir(root.path.join("directory.mcap")).expect("create non-regular fixture");

    assert_eq!(
        index_file(&root.path, Path::new("missing.mcap"), None, &test_limits()),
        Err(IndexError::Path(PathErrorKind::Missing))
    );
    for path in [
        Path::new("final-link.mcap"),
        Path::new("parent-link/evidence.mcap"),
        Path::new("../evidence.mcap"),
        Path::new("/absolute/evidence.mcap"),
    ] {
        assert_eq!(
            index_file(&root.path, path, None, &test_limits()),
            Err(IndexError::Path(PathErrorKind::UnsafeResolution))
        );
    }
    assert_eq!(
        index_file(
            &root.path,
            Path::new("directory.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Path(PathErrorKind::NotRegular))
    );
    assert_eq!(
        index_file(
            Path::new("relative-root"),
            Path::new("evidence.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Path(PathErrorKind::Invalid))
    );
}

#[test]
fn expected_hash_detects_changed_evidence_without_disclosing_values() {
    let root = TestRoot::new();
    let bytes = fixture(FixtureOptions::default());
    root.write("evidence.mcap", &bytes);
    let wrong = AdapterByteSha256::from_bytes([0x5a; 32]);

    let error = index_file(
        &root.path,
        Path::new("evidence.mcap"),
        Some(wrong),
        &test_limits(),
    )
    .expect_err("reject changed content");
    assert_eq!(error, IndexError::HashMismatch);
    let rendered = format!("{error:?} {error}");
    assert!(!rendered.contains("evidence.mcap"));
    assert!(!rendered.contains("/camera/raw"));
    assert!(!rendered.contains("5a5a"));
}

#[test]
fn truncation_data_crc_and_summary_crc_fail_closed() {
    let root = TestRoot::new();
    let bytes = fixture(FixtureOptions {
        chunks: Setting::Off,
        ..FixtureOptions::default()
    });

    root.write("truncated.mcap", &bytes[..bytes.len() - 3]);
    assert!(matches!(
        index_file(
            &root.path,
            Path::new("truncated.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Corrupt(_))
    ));

    let mut bad_data_crc = bytes.clone();
    let message = record_positions(&bad_data_crc, mcap::records::op::MESSAGE)[0];
    bad_data_crc[message + 9 + 22] ^= 0x80;
    root.write("bad-data-crc.mcap", &bad_data_crc);
    assert_eq!(
        index_file(
            &root.path,
            Path::new("bad-data-crc.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Corrupt(CorruptionKind::Checksum))
    );

    let mut bad_summary_crc = bytes;
    let summary_crc_offset = bad_summary_crc.len() - mcap::MAGIC.len() - 4;
    bad_summary_crc[summary_crc_offset] ^= 0x01;
    root.write("bad-summary-crc.mcap", &bad_summary_crc);
    assert_eq!(
        index_file(
            &root.path,
            Path::new("bad-summary-crc.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Corrupt(CorruptionKind::Checksum))
    );
}

#[test]
fn malformed_chunk_index_is_rejected_even_when_summary_crc_is_disabled() {
    let root = TestRoot::new();
    let mut bytes = fixture(FixtureOptions {
        summary_crc: Setting::Off,
        ..FixtureOptions::default()
    });
    let chunk_index = record_positions(&bytes, mcap::records::op::CHUNK_INDEX)[0];
    let chunk_start_field = chunk_index + 9 + 16;
    bytes[chunk_start_field..chunk_start_field + 8].copy_from_slice(&u64::MAX.to_le_bytes());
    root.write("bad-index.mcap", &bytes);

    assert_eq!(
        index_file(
            &root.path,
            Path::new("bad-index.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Corrupt(CorruptionKind::Index))
    );
}

#[test]
fn malformed_summary_statistics_are_rejected_without_crc_assistance() {
    let root = TestRoot::new();
    let mut bytes = fixture(FixtureOptions {
        summary_crc: Setting::Off,
        ..FixtureOptions::default()
    });
    let statistics = record_positions(&bytes, mcap::records::op::STATISTICS)[0];
    let message_count = statistics + 9;
    bytes[message_count..message_count + 8].copy_from_slice(&99_u64.to_le_bytes());
    root.write("bad-summary.mcap", &bytes);

    assert_eq!(
        index_file(
            &root.path,
            Path::new("bad-summary.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::Corrupt(CorruptionKind::Summary))
    );
}

#[test]
fn conflicting_duplicate_channel_id_is_rejected() {
    let root = TestRoot::new();
    let mut bytes = fixture(FixtureOptions {
        chunks: Setting::Off,
        summary: Setting::Off,
        data_crc: Setting::Off,
        summary_crc: Setting::Off,
        second_channel: Setting::On,
    });
    let channels = record_positions(&bytes, mcap::records::op::CHANNEL);
    assert_eq!(channels.len(), 2);
    let first_id = [bytes[channels[0] + 9], bytes[channels[0] + 10]];
    bytes[channels[1] + 9..channels[1] + 11].copy_from_slice(&first_id);
    root.write("duplicate-channel.mcap", &bytes);

    assert_eq!(
        index_file(
            &root.path,
            Path::new("duplicate-channel.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::DuplicateDefinition(DefinitionKind::Channel))
    );
}

#[test]
fn conflicting_duplicate_schema_id_is_rejected() {
    let root = TestRoot::new();
    let mut bytes = fixture(FixtureOptions {
        chunks: Setting::Off,
        summary: Setting::Off,
        data_crc: Setting::Off,
        summary_crc: Setting::Off,
        second_channel: Setting::On,
    });
    let schemas = record_positions(&bytes, mcap::records::op::SCHEMA);
    assert_eq!(schemas.len(), 2);
    let first_id = [bytes[schemas[0] + 9], bytes[schemas[0] + 10]];
    bytes[schemas[1] + 9..schemas[1] + 11].copy_from_slice(&first_id);
    root.write("duplicate-schema.mcap", &bytes);

    assert_eq!(
        index_file(
            &root.path,
            Path::new("duplicate-schema.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::DuplicateDefinition(DefinitionKind::Schema))
    );
}

#[test]
fn unknown_chunk_compression_is_rejected_before_decompression() {
    let root = TestRoot::new();
    let mut bytes = fixture(FixtureOptions {
        summary: Setting::Off,
        data_crc: Setting::Off,
        summary_crc: Setting::Off,
        ..FixtureOptions::default()
    });
    let chunk = record_positions(&bytes, mcap::records::op::CHUNK)[0];
    let compression_length = u32::from_le_bytes(
        bytes[chunk + 9 + 28..chunk + 9 + 32]
            .try_into()
            .expect("compression length bytes"),
    );
    assert_eq!(compression_length, 4);
    assert_eq!(&bytes[chunk + 9 + 32..chunk + 9 + 36], b"zstd");
    bytes[chunk + 9 + 32..chunk + 9 + 36].copy_from_slice(b"xxxx");
    root.write("unsupported-compression.mcap", &bytes);

    assert_eq!(
        index_file(
            &root.path,
            Path::new("unsupported-compression.mcap"),
            None,
            &test_limits()
        ),
        Err(IndexError::UnsupportedCompression)
    );
}

#[test]
fn file_and_chunk_budgets_fail_closed() {
    let root = TestRoot::new();
    let chunked = fixture(FixtureOptions::default());
    let linear = fixture(FixtureOptions {
        chunks: Setting::Off,
        ..FixtureOptions::default()
    });
    root.write("chunked.mcap", &chunked);
    root.write("linear.mcap", &linear);

    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_file_bytes: linear.len() as u64 - 1,
            ..test_limits()
        },
        LimitKind::FileBytes,
    );
    assert_limit(
        &root,
        "chunked.mcap",
        &IndexLimits {
            max_chunks: 0,
            ..test_limits()
        },
        LimitKind::Chunks,
    );
    assert_limit(
        &root,
        "chunked.mcap",
        &IndexLimits {
            max_decoded_chunk_bytes: 1,
            ..test_limits()
        },
        LimitKind::DecodedChunkBytes,
    );
    assert_limit(
        &root,
        "chunked.mcap",
        &IndexLimits {
            max_total_decoded_chunk_bytes: 1,
            ..test_limits()
        },
        LimitKind::TotalDecodedChunkBytes,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_record_bytes: 1,
            ..test_limits()
        },
        LimitKind::RecordBytes,
    );
}

#[test]
fn fact_materialization_budgets_fail_closed() {
    let root = TestRoot::new();
    let linear = fixture(FixtureOptions {
        chunks: Setting::Off,
        ..FixtureOptions::default()
    });
    root.write("linear.mcap", &linear);

    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_schema_records: 0,
            ..test_limits()
        },
        LimitKind::SchemaRecords,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_schema_bytes: 1,
            ..test_limits()
        },
        LimitKind::SchemaBytes,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_channel_records: 0,
            ..test_limits()
        },
        LimitKind::ChannelRecords,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_message_records: 1,
            ..test_limits()
        },
        LimitKind::MessageRecords,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_message_bytes: 1,
            ..test_limits()
        },
        LimitKind::MessageBytes,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_metadata_records: 0,
            ..test_limits()
        },
        LimitKind::MetadataRecords,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_metadata_bytes: 1,
            ..test_limits()
        },
        LimitKind::MetadataBytes,
    );
    assert_limit(
        &root,
        "linear.mcap",
        &IndexLimits {
            max_string_bytes: 1,
            ..test_limits()
        },
        LimitKind::StringBytes,
    );
}

fn assert_limit(root: &TestRoot, path: &str, limits: &IndexLimits, expected: LimitKind) {
    assert_eq!(
        index_file(&root.path, Path::new(path), None, limits),
        Err(IndexError::LimitExceeded(expected))
    );
}

// Test-only fixture budgets. They are not a production recommendation and do
// not settle the open M1 resource-policy decision.
fn test_limits() -> IndexLimits {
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

fn fixture(options: FixtureOptions) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let cursor = Cursor::new(&mut bytes);
        let compression = options.chunks.enabled().then_some(Compression::Zstd);
        let mut writer = WriteOptions::new()
            .profile("engram-test")
            .library("engram-mcap-adapter-tests")
            .use_chunks(options.chunks.enabled())
            .compression(compression)
            .emit_summary_records(options.summary.enabled())
            .emit_summary_offsets(options.summary.enabled())
            .calculate_data_section_crc(options.data_crc.enabled())
            .calculate_summary_section_crc(options.summary_crc.enabled())
            .create(cursor)
            .expect("create MCAP writer");

        let schema_id = writer
            .add_schema(
                "engram.test.Sample",
                "protobuf",
                b"deterministic-schema-bytes",
            )
            .expect("add schema");
        let mut channel_metadata = BTreeMap::new();
        channel_metadata.insert("sensor".to_owned(), "camera".to_owned());
        let first_channel = writer
            .add_channel(schema_id, "/camera/raw", "protobuf", &channel_metadata)
            .expect("add first channel");
        writer
            .write_to_known_channel(
                &MessageHeader {
                    channel_id: first_channel,
                    sequence: 7,
                    log_time: 9_000_000_000_000_000_123,
                    publish_time: u64::MAX - 7,
                },
                b"first-message",
            )
            .expect("write first message");

        let second_channel = if options.second_channel.enabled() {
            let second_schema = writer
                .add_schema("engram.test.Second", "protobuf", b"different-schema-bytes")
                .expect("add second schema");
            Some(
                writer
                    .add_channel(second_schema, "/imu/raw", "protobuf", &BTreeMap::new())
                    .expect("add second channel"),
            )
        } else {
            None
        };
        writer
            .write_to_known_channel(
                &MessageHeader {
                    channel_id: second_channel.unwrap_or(first_channel),
                    sequence: 8,
                    log_time: 100,
                    publish_time: 42,
                },
                b"second-message",
            )
            .expect("write second message");

        writer
            .write_metadata(&Metadata {
                name: "sensor-context".to_owned(),
                metadata: BTreeMap::from([("site".to_owned(), "test-bay".to_owned())]),
            })
            .expect("write metadata");
        writer.finish().expect("finish MCAP writer");
    }
    bytes
}

fn digest(bytes: &[u8]) -> AdapterByteSha256 {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    AdapterByteSha256::from_bytes(hasher.finalize().into())
}

fn record_positions(bytes: &[u8], opcode: u8) -> Vec<usize> {
    let mut positions = Vec::new();
    let mut cursor = mcap::MAGIC.len();
    let end_magic = bytes.len() - mcap::MAGIC.len();
    while cursor < end_magic {
        assert!(
            cursor + 9 <= end_magic,
            "top-level record header is present"
        );
        let body_len = u64::from_le_bytes(
            bytes[cursor + 1..cursor + 9]
                .try_into()
                .expect("record length bytes"),
        );
        let next = cursor + 9 + usize::try_from(body_len).expect("fixture record length");
        assert!(next <= end_magic, "top-level record body is present");
        if bytes[cursor] == opcode {
            positions.push(cursor);
        }
        cursor = next;
    }
    positions
}
