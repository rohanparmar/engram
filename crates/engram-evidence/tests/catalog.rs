use std::collections::BTreeMap;

use engram_evidence::{
    CatalogError, CatalogedMcap, ChannelId, ContentSha256, EvidenceId, LocalLocator, McapChannel,
    McapMessage, McapSelection, PrivacyClass, StableLocator,
};

const EVIDENCE_ID: [u8; 16] = [
    0x01, 0x92, 0x00, 0x00, 0x00, 0x00, 0x70, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x42,
];
const FIXTURE_BYTES: &[u8] = b"synthetic-mcap-fixture-identity";
const MATCH_TIME: u64 = 1_700_000_000_000_000_101;

#[test]
fn an_exact_event_selector_opens_every_matching_message_in_stable_order() {
    let catalog = fixture_catalog();
    let reference = catalog
        .reference(McapSelection::at("/camera/front/raw", MATCH_TIME).unwrap())
        .unwrap();

    let resolved = catalog
        .resolve(&reference, ContentSha256::digest(FIXTURE_BYTES))
        .unwrap();

    assert_eq!(resolved.evidence_id(), EvidenceId::new(EVIDENCE_ID));
    assert_eq!(resolved.content(), ContentSha256::digest(FIXTURE_BYTES));
    assert_eq!(resolved.messages().len(), 2);
    assert_eq!(resolved.messages()[0].message_order(), 0);
    assert_eq!(resolved.messages()[1].message_order(), 2);
    assert_eq!(resolved.messages()[0].channel_message_order(), 0);
    assert_eq!(resolved.messages()[1].channel_message_order(), 1);
    assert_eq!(resolved.messages()[0].log_time_ns(), MATCH_TIME);
    assert_eq!(
        resolved.messages()[1].publish_time_ns(),
        1_700_000_000_000_000_102
    );
    assert_eq!(resolved.topic(), "/camera/front/raw");
    assert_eq!(
        resolved
            .sensor_metadata()
            .get("sensor_kind")
            .map(String::as_str),
        Some("camera")
    );
}

#[test]
fn half_open_time_and_channel_frame_ranges_are_conjunctive() {
    let catalog = fixture_catalog();
    let selection = McapSelection::half_open(
        "/camera/front/raw",
        MATCH_TIME,
        MATCH_TIME.checked_add(1).unwrap(),
    )
    .unwrap()
    .with_channel_message_range(1, 2)
    .unwrap();
    let reference = catalog.reference(selection).unwrap();

    let resolved = catalog
        .resolve(&reference, ContentSha256::digest(FIXTURE_BYTES))
        .unwrap();

    assert_eq!(resolved.messages().len(), 1);
    assert_eq!(resolved.messages()[0].message_order(), 2);
    assert_eq!(resolved.messages()[0].channel_message_order(), 1);
}

#[test]
fn a_changed_object_is_rejected_before_any_selection_is_returned() {
    let catalog = fixture_catalog();
    let reference = catalog
        .reference(McapSelection::at("/camera/front/raw", MATCH_TIME).unwrap())
        .unwrap();

    assert_eq!(
        catalog.resolve(&reference, ContentSha256::digest(b"changed")),
        Err(CatalogError::ContentChanged)
    );
}

#[test]
fn missing_topic_empty_range_and_foreign_reference_fail_closed() {
    let catalog = fixture_catalog();
    assert_eq!(
        McapSelection::half_open("/camera/front/raw", 5, 5),
        Err(CatalogError::InvalidSelection)
    );
    assert_eq!(
        catalog.reference(McapSelection::at("/missing", MATCH_TIME).unwrap()),
        Err(CatalogError::SelectionEmpty)
    );

    let foreign = CatalogedMcap::new(
        EvidenceId::new([0x55; 16]),
        StableLocator::Local(LocalLocator::new("site-root", "other.mcap").unwrap()),
        ContentSha256::digest(b"other"),
        5,
        PrivacyClass::SiteInternal,
        vec![McapChannel::new(
            ChannelId::new(1),
            "/camera/front/raw",
            "json",
            BTreeMap::new(),
        )
        .unwrap()],
        vec![McapMessage::new(1, 0, 0, MATCH_TIME, MATCH_TIME)],
    )
    .unwrap();
    let foreign_reference = foreign
        .reference(McapSelection::at("/camera/front/raw", MATCH_TIME).unwrap())
        .unwrap();
    assert_eq!(
        catalog.resolve(&foreign_reference, ContentSha256::digest(FIXTURE_BYTES)),
        Err(CatalogError::ReferenceMismatch)
    );
}

fn fixture_catalog() -> CatalogedMcap {
    let camera_metadata = BTreeMap::from([
        ("frame_id".to_owned(), "camera_front_optical".to_owned()),
        ("sensor_kind".to_owned(), "camera".to_owned()),
    ]);
    let joint_metadata = BTreeMap::from([
        ("frame_id".to_owned(), "base_link".to_owned()),
        ("sensor_kind".to_owned(), "joint_state".to_owned()),
    ]);
    CatalogedMcap::new(
        EvidenceId::new(EVIDENCE_ID),
        StableLocator::Local(LocalLocator::new("site-root", "synthetic-two-channel.mcap").unwrap()),
        ContentSha256::digest(FIXTURE_BYTES),
        857,
        PrivacyClass::SensitivePersonal,
        vec![
            McapChannel::new(
                ChannelId::new(1),
                "/camera/front/raw",
                "json",
                camera_metadata,
            )
            .unwrap(),
            McapChannel::new(
                ChannelId::new(2),
                "/joint_states/raw",
                "json",
                joint_metadata,
            )
            .unwrap(),
        ],
        vec![
            McapMessage::new(1, 0, 0, MATCH_TIME, 1_700_000_000_000_000_001),
            McapMessage::new(
                2,
                1,
                0,
                1_700_000_000_000_000_050,
                1_700_000_000_000_000_200,
            ),
            McapMessage::new(1, 2, 1, MATCH_TIME, 1_700_000_000_000_000_102),
            McapMessage::new(
                2,
                3,
                1,
                1_700_000_000_000_000_300,
                1_700_000_000_000_000_250,
            ),
        ],
    )
    .unwrap()
}
