//! Actual MCAP parsing and exact catalog selection at the buffered owner's limit.
use super::*;
use engram_evidence::{
    CatalogedMcap, ChannelId, ContentSha256, EvidenceId, LocalLocator, McapChannel, McapSelection,
    StableLocator,
};
use engram_mcap_adapter::{index_bytes, AdapterByteSha256, IndexLimits};

// Preserve the pinned generator's unchunked schema/channel definitions and zero-CRC
// footer. Repeat one real message record; physical/channel ordinals remain assigned
// by the real indexer, never invented by an oversized response DTO.
fn repeated_mcap(count: usize) -> Vec<u8> {
    let original =
        include_bytes!("../../../../../../adapters/mcap/fixtures/synthetic-two-channel.mcap");
    let mut bytes = original[..8].to_vec();
    let mut offset = 8;
    let mut first_message = None;
    while offset < original.len() - 8 {
        let opcode = original[offset];
        let length = usize::try_from(u64::from_le_bytes(
            original[offset + 1..offset + 9].try_into().unwrap(),
        ))
        .unwrap();
        let end = offset + 9 + length;
        let record = &original[offset..end];
        if opcode == 5 {
            if first_message.is_none() {
                first_message = Some(record);
                for _ in 0..count {
                    bytes.extend_from_slice(record);
                }
            }
        } else {
            bytes.extend_from_slice(record);
        }
        offset = end;
    }
    assert!(first_message.is_some());
    bytes.extend_from_slice(&original[original.len() - 8..]);
    bytes
}

#[test]
fn native_evidence_preserves_256_selected_messages_and_refuses_257() {
    let bytes = repeated_mcap(257);
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let event = Uuid::parse_str("01950000-0000-7000-8000-000000000002").unwrap();
    let content = ContentSha256::from_bytes(digest);
    let catalog = indexed_catalog(&bytes, digest, event);
    let import = Uuid::parse_str("01950000-0000-7000-8000-000000000001").unwrap();
    let selection = NativeEvidenceSelection::new(import, event, 0).unwrap();
    for count in [256, 257] {
        let reference = EvidenceReference {
            evidence_id: event.as_bytes().to_vec(),
            channel_or_topic: "/camera/front/raw".into(),
            frame_start: Some(0),
            frame_end: Some(count),
            ..Default::default()
        };
        let exact = catalog
            .reference(
                McapSelection::all_time(&reference.channel_or_topic)
                    .unwrap()
                    .with_channel_message_range(0, count)
                    .unwrap(),
            )
            .unwrap();
        let resolved = catalog.resolve(&exact, content).unwrap();
        assert_eq!(resolved.messages().len(), usize::try_from(count).unwrap());
        assert_eq!(resolved.file_bytes(), u64::try_from(bytes.len()).unwrap());
        let prepared = PreparedEvidence::new(
            selection,
            b"bounded projection input",
            &reference,
            &resolved,
        );
        if count == 257 {
            assert!(matches!(
                prepared.map_err(NativeEvidenceReadError::from),
                Err(NativeEvidenceReadError::ResourceLimit)
            ));
        } else {
            let prepared =
                prepared.unwrap_or_else(|_| panic!("256 real selected records must fit"));
            let projection = prepared
                .project(
                    &bytes,
                    &crate::homewalk::native_profile::SOURCE_INDEX_LIMITS,
                )
                .unwrap_or_else(|_| {
                    panic!("256 selected original messages must also fit the derived MCAP")
                });
            assert_eq!(projection.source_coordinates.len(), 256);
            assert_eq!(projection.source_byte_integrity_sha256.as_bytes(), &digest);
            assert_ne!(projection.bytes, bytes);
            let result = prepared.finish(
                ExactTimestamp::new(1_700_000_000, 0).unwrap(),
                [1; 32],
                [2; 32],
            );
            assert_eq!(result.messages().len(), 256);
            assert_eq!(result.content_sha256(), &digest);
            assert_eq!(result.signed_reference(), &reference);
            for (ordinal, message) in result.messages().iter().enumerate() {
                assert_eq!(message.message_order(), u64::try_from(ordinal).unwrap());
                assert_eq!(
                    message.channel_message_order(),
                    u64::try_from(ordinal).unwrap()
                );
                assert_eq!(message.channel_id().get(), 1);
                assert_eq!(message.log_time_ns(), 1_700_000_000_000_000_101);
                assert_eq!(message.publish_time_ns(), 1_700_000_000_000_000_001);
            }
        }
    }
}

fn indexed_catalog(bytes: &[u8], digest: [u8; 32], event: Uuid) -> CatalogedMcap {
    let raw = index_bytes(
        bytes,
        Some(AdapterByteSha256::from_bytes(digest)),
        &IndexLimits {
            max_file_bytes: 65_536,
            max_record_bytes: 65_536,
            max_chunks: 0,
            max_decoded_chunk_bytes: 0,
            max_total_decoded_chunk_bytes: 0,
            max_schema_records: 1,
            max_schema_bytes: 4096,
            max_channel_records: 2,
            max_message_records: 257,
            max_message_bytes: 65_536,
            max_metadata_records: 0,
            max_metadata_bytes: 4096,
            max_string_bytes: 4096,
            max_attachment_records: 0,
        },
    )
    .unwrap();
    assert_eq!(raw.messages.len(), 257);
    assert_eq!(raw.byte_integrity_sha256.as_bytes(), &digest);
    let content = ContentSha256::from_bytes(digest);
    let channels = raw
        .channels
        .iter()
        .map(|channel| {
            McapChannel::new(
                ChannelId::new(channel.id),
                &channel.topic,
                &channel.message_encoding,
                channel.metadata.clone(),
            )
            .unwrap()
        })
        .collect();
    let messages = raw
        .messages
        .iter()
        .map(|message| {
            McapMessage::new(
                message.channel_id,
                message.message_ordinal,
                message.channel_message_ordinal,
                message.log_time_ns,
                message.publish_time_ns,
            )
        })
        .collect();
    CatalogedMcap::new(
        EvidenceId::new(*event.as_bytes()),
        StableLocator::Local(LocalLocator::new("resource-test", "synthetic.mcap").unwrap()),
        content,
        raw.file_bytes,
        PrivacyClass::SensitivePersonal,
        channels,
        messages,
    )
    .unwrap()
}
