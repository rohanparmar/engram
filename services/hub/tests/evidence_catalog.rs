use std::path::Path;

use engram_core::proto::{EventEnvelope, EvidenceReference};
use engram_evidence::{EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use engram_hub::evidence::{
    EvidenceCatalog, EvidenceCatalogError, IndexMcap, LocalMcapSource, ReadCapability,
};
use prost_types::Timestamp;

const EVIDENCE_ID: [u8; 16] = [
    0x01, 0x92, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42,
];
const MATCH_TIME: u64 = 1_700_000_000_000_000_101;

#[test]
fn local_catalog_indexes_links_and_reopens_an_exact_signed_event_reference() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::new(source);
    let request = IndexMcap {
        evidence_id: EvidenceId::new(EVIDENCE_ID),
        locator: StableLocator::Local(
            LocalLocator::new("fixture-root", "synthetic-two-channel.mcap").unwrap(),
        ),
        privacy: PrivacyClass::SensitivePersonal,
    };

    let first = catalog
        .index_mcap(&request, &ReadCapability::CatalogLocator)
        .unwrap();
    assert!(!first.replayed());
    assert_eq!(first.channel_count(), 2);
    assert_eq!(first.message_count(), 4);
    let replay = catalog
        .index_mcap(&request, &ReadCapability::CatalogLocator)
        .unwrap();
    assert!(replay.replayed());
    assert_eq!(replay.content(), first.content());

    let opened = catalog
        .open_event_reference(&fixture_event(), 0, &ReadCapability::CatalogLocator)
        .unwrap();
    assert_eq!(opened.evidence_id(), EvidenceId::new(EVIDENCE_ID));
    assert_eq!(opened.messages().len(), 2);
    assert_eq!(opened.messages()[0].message_order(), 0);
    assert_eq!(opened.messages()[1].message_order(), 2);
    assert_eq!(opened.topic(), "/camera/front/raw");
}

#[test]
fn an_event_cannot_reconstruct_or_broaden_a_missing_catalog_reference() {
    let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/mcap/fixtures");
    let source = LocalMcapSource::new("fixture-root", fixture_root, fixture_limits()).unwrap();
    let mut catalog = EvidenceCatalog::new(source);

    assert_eq!(
        catalog.open_event_reference(&fixture_event(), 0, &ReadCapability::CatalogLocator,),
        Err(EvidenceCatalogError::NotFound)
    );
    assert_eq!(
        catalog.open_event_reference(&fixture_event(), 1, &ReadCapability::CatalogLocator,),
        Err(EvidenceCatalogError::InvalidReference)
    );
}

fn fixture_event() -> EventEnvelope {
    EventEnvelope {
        evidence_refs: vec![EvidenceReference {
            evidence_id: EVIDENCE_ID.to_vec(),
            start_time: Some(timestamp(MATCH_TIME)),
            end_time: None,
            frame_start: None,
            frame_end: None,
            region_2d: None,
            region_3d: None,
            coordinate_frame: "camera_front_optical".to_owned(),
            channel_or_topic: "/camera/front/raw".to_owned(),
            transcript_span: String::new(),
            metadata: None,
        }],
        ..EventEnvelope::default()
    }
}

fn timestamp(value: u64) -> Timestamp {
    Timestamp {
        seconds: i64::try_from(value / 1_000_000_000).unwrap(),
        nanos: i32::try_from(value % 1_000_000_000).unwrap(),
    }
}

fn fixture_limits() -> engram_mcap_adapter::IndexLimits {
    engram_mcap_adapter::IndexLimits {
        max_file_bytes: 64 * 1_024 * 1_024,
        max_record_bytes: 16 * 1_024 * 1_024,
        max_chunks: 1_024,
        max_decoded_chunk_bytes: 64 * 1_024 * 1_024,
        max_total_decoded_chunk_bytes: 256 * 1_024 * 1_024,
        max_schema_records: 4_096,
        max_schema_bytes: 32 * 1_024 * 1_024,
        max_channel_records: 4_096,
        max_message_records: 1_000_000,
        max_message_bytes: 256 * 1_024 * 1_024,
        max_metadata_records: 4_096,
        max_metadata_bytes: 32 * 1_024 * 1_024,
        max_string_bytes: 64 * 1_024,
        max_attachment_records: 1_024,
    }
}
