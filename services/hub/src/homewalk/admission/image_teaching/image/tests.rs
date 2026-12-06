//! MCAP/payload boundary regressions using the public indexer and projector.
//! These resealed in-memory containers are synthetic counterexamples, not native
//! source-admission or producer acceptance. Retained producer files stay unchanged.

use super::{verify_many, HomewalkTeachingImage};
use engram_core::homewalk_app_inventory::decode_app_rgb_frame;
use engram_core::homewalk_native_archive::{decode_native_archive, NativeArchiveLimits};
use engram_mcap_adapter::projection::{
    project_exact_messages, ExactMcapProjection, ExactMessageCoordinate, ProjectionLimits,
};
use engram_mcap_adapter::{index_bytes, visit_indexed_messages, AdapterByteSha256};
use sha2::{Digest, Sha256};

fn record(tag: u8, content: &[u8]) -> Vec<u8> {
    [
        vec![tag],
        u64::try_from(content.len()).unwrap().to_le_bytes().to_vec(),
        content.to_vec(),
    ]
    .concat()
}
fn string(value: &[u8]) -> Vec<u8> {
    [
        u32::try_from(value.len()).unwrap().to_le_bytes().to_vec(),
        value.to_vec(),
    ]
    .concat()
}

fn original_rgb() -> Vec<u8> {
    let archive = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/engram-core/fixtures/homewalk/v1/fixtures/app-source-2271d48/capture.homewalk"),
    )
    .unwrap();
    let archive = decode_native_archive(
        &archive,
        NativeArchiveLimits {
            max_archive_bytes: 67_108_864,
            max_decoded_bytes: 67_108_864,
            max_members: 4096,
        },
    )
    .unwrap();
    let source = archive.member_by_path("evidence/streams/9b1679089fe7cb4545c8f4fed5b9482151d6ecbe9cd3de4ebaef671c552a6363.mcap")
        .unwrap().decoded_bytes();
    let mut selected = None;
    visit_indexed_messages(
        source,
        AdapterByteSha256::from_bytes(Sha256::digest(source).into()),
        &super::super::super::native_evidence::SOURCE_INDEX_LIMITS,
        |fact, body| {
            if fact.sequence == 2 && decode_app_rgb_frame(body, 67_108_864).is_ok() {
                assert!(selected.is_none());
                selected = Some(body.to_vec());
            }
            Ok::<_, ()>(())
        },
    )
    .unwrap();
    selected.unwrap()
}

fn non_applicable_rgb(body: &[u8]) -> Vec<u8> {
    let field = |tag: u8, value: &[u8]| {
        let mut encoded = vec![(tag << 3) | 2];
        prost::encoding::encode_varint(u64::try_from(value.len()).unwrap(), &mut encoded);
        encoded.extend_from_slice(value);
        encoded
    };
    let rgb = decode_app_rgb_frame(body, 67_108_864).unwrap();
    let original = rgb.header().original_wire();
    let old_header = field(1, original);
    assert!(body.starts_with(&old_header));
    let applicable = field(12, b"APPLICABLE");
    assert!(original.ends_with(&applicable));
    let header = [
        &original[..original.len() - applicable.len()],
        &field(12, b"NOT_APPLICABLE"),
    ]
    .concat();
    [field(1, &header), body[old_header.len()..].to_vec()].concat()
}

fn projected(
    topic: &str,
    schema: &str,
    encoding: &str,
    applicable: bool,
) -> (ExactMcapProjection, HomewalkTeachingImage) {
    let original = original_rgb();
    let body = if applicable {
        original
    } else {
        non_applicable_rgb(&original)
    };
    let frame = decode_app_rgb_frame(&body, 67_108_864).unwrap();
    let image = HomewalkTeachingImage {
        source: None,
        message_wire_sha256: Sha256::digest(&body).to_vec(),
        header_wire_sha256: Sha256::digest(frame.header().original_wire()).to_vec(),
        pixel_payload_sha256: frame.payload_sha256().to_vec(),
        width: frame.width(),
        height: frame.height(),
    };
    let source = [
        b"\x89MCAP0\r\n".to_vec(),
        record(
            1,
            &[string(b""), string(b"engram-image-teaching-synthetic-test")].concat(),
        ),
        record(
            3,
            &[
                7_u16.to_le_bytes().to_vec(),
                string(schema.as_bytes()),
                string(b"protobuf"),
                string(b"synthetic-schema-at-image-boundary"),
            ]
            .concat(),
        ),
        record(
            4,
            &[
                42_u16.to_le_bytes().to_vec(),
                7_u16.to_le_bytes().to_vec(),
                string(topic.as_bytes()),
                string(encoding.as_bytes()),
                0_u32.to_le_bytes().to_vec(),
            ]
            .concat(),
        ),
        record(
            5,
            &[
                42_u16.to_le_bytes().to_vec(),
                2_u32.to_le_bytes().to_vec(),
                100_u64.to_le_bytes().to_vec(),
                200_u64.to_le_bytes().to_vec(),
                body,
            ]
            .concat(),
        ),
        record(15, &[0; 4]),
        record(2, &[0; 20]),
        b"\x89MCAP0\r\n".to_vec(),
    ]
    .concat();
    let limits = &super::super::super::native_evidence::SOURCE_INDEX_LIMITS;
    let index = index_bytes(&source, None, limits).unwrap();
    let fact = &index.messages[0];
    let coordinate = ExactMessageCoordinate {
        record_ordinal: fact.record_ordinal,
        message_ordinal: fact.message_ordinal,
        channel_message_ordinal: fact.channel_message_ordinal,
        channel_id: fact.channel_id,
        sequence: fact.sequence,
        log_time_ns: fact.log_time_ns,
        publish_time_ns: fact.publish_time_ns,
        data_bytes: fact.data_bytes,
        data_byte_sha256: fact.data_byte_sha256,
    };
    let projection = project_exact_messages(
        &source,
        index.byte_integrity_sha256,
        &[coordinate],
        limits,
        &ProjectionLimits {
            max_selected_messages: 1,
            max_output_bytes: 67_108_864,
        },
    )
    .unwrap();
    (projection, image)
}

#[tokio::test]
async fn rgb_teaching_requires_its_exact_mcap_channel_and_schema() {
    let rgb_schema = "homewalk.v2.topics.v1.RgbFrame";
    let (projection, image) = projected("/homewalk/v2/rgb", rgb_schema, "protobuf", true);
    assert_eq!(verify_many(projection, vec![image]).await.unwrap().len(), 1);
    for (topic, schema, encoding) in [
        ("/homewalk/v2/imu", rgb_schema, "protobuf"),
        (
            "/homewalk/v2/rgb",
            "homewalk.v2.topics.v1.ImuSample",
            "protobuf",
        ),
        ("/homewalk/v2/rgb", rgb_schema, "json"),
    ] {
        let (projection, image) = projected(topic, schema, encoding, true);
        assert!(
            verify_many(projection, vec![image]).await.is_err(),
            "an RGB-shaped payload must not override the MCAP topic/schema/encoding"
        );
    }
}

#[tokio::test]
async fn rgb_teaching_refuses_a_not_applicable_original_header() {
    let (projection, image) = projected(
        "/homewalk/v2/rgb",
        "homewalk.v2.topics.v1.RgbFrame",
        "protobuf",
        false,
    );
    assert!(verify_many(projection, vec![image]).await.is_err());
}
