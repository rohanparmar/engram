//! Synthetic typed HUMAN intent for shape/admission tests; no native bytes or grants.

use engram_core::homewalk_image_teaching::VERSION;
use engram_core::proto::{
    homewalk_image_entity_intent::Decision, HomewalkHumanImageTeaching, HomewalkImageEntityIntent,
    HomewalkImagePoint, HomewalkNamedImageEntity, HomewalkSourceSelection, HomewalkTeachingImage,
    PrivacyClass, Scope, TimeInterval,
};
use prost_types::Timestamp;

fn id(last: u8) -> Vec<u8> {
    vec![1, 152, 154, 188, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, last]
}

fn interval() -> TimeInterval {
    TimeInterval {
        start: Some(Timestamp {
            seconds: 1_700_000_000,
            nanos: 123_456_000,
        }),
        end: None,
    }
}

pub fn assertion() -> HomewalkHumanImageTeaching {
    HomewalkHumanImageTeaching {
        contract_version: VERSION.into(),
        scope: Some(Scope {
            tenant_id: id(2),
            site_id: id(3),
            purpose: "home-memory".into(),
            privacy_class: PrivacyClass::SensitivePersonal as i32,
            ..Scope::default()
        }),
        source_import_id: id(4),
        source_import_request_sha256: vec![19; 32],
        image: Some(HomewalkTeachingImage {
            source: Some(HomewalkSourceSelection {
                event_id: id(5),
                evidence_ref_ordinal: Some(0),
            }),
            message_wire_sha256: vec![21; 32],
            header_wire_sha256: vec![22; 32],
            pixel_payload_sha256: vec![23; 32],
            width: 640,
            height: 480,
        }),
        object: Some(HomewalkImageEntityIntent {
            decision: Some(Decision::CreateDistinct(HomewalkNamedImageEntity {
                name: "An arbitrary camera".into(),
                alias_valid_time: Some(interval()),
            })),
            image_point: Some(HomewalkImagePoint {
                x: Some(0.0),
                y: Some(1.0),
            }),
        }),
        place: Some(HomewalkImageEntityIntent {
            decision: Some(Decision::SelectExistingEntityId(id(6))),
            image_point: None,
        }),
        world_valid_time: Some(TimeInterval {
            start: Some(Timestamp {
                seconds: 1_699_999_999,
                nanos: 123_456_789,
            }),
            end: None,
        }),
        initial_confidence: Some(0.0),
        predicate: "normal_location".into(),
    }
}
