//! Internal correlations in declared facts; original-byte verification is separate.

use super::{
    AppInventoryChannel, AppInventoryDocument, Error, InventoryProfile, APP_DESCRIPTOR_SHA256,
};
use std::collections::{BTreeMap, BTreeSet};

const EMPTY_SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

// Fixed 8f Swift topic definitions, also checked against the generated catalog.
// Its declared catalog identifier is intentionally not called a self digest.
const TOPICS: [(&str, &str, &str, bool, Option<&str>); 15] = [
    ("audio", "AudioChunk", "AUDIO", false, Some("AUDIO")),
    (
        "camera/intrinsics",
        "CameraIntrinsics",
        "ARKIT",
        true,
        Some("CAMERA_INTRINSICS"),
    ),
    (
        "camera/pose",
        "CameraPose",
        "ARKIT",
        true,
        Some("CAMERA_POSE"),
    ),
    (
        "confidence",
        "ConfidenceFrame",
        "MEDIA_PRESENTATION",
        true,
        None,
    ),
    ("consent", "ConsentEvent", "DEVICE_MONOTONIC", false, None),
    (
        "depth",
        "DepthFrame",
        "MEDIA_PRESENTATION",
        true,
        Some("DEPTH"),
    ),
    ("hand_pose", "HandPose", "ARKIT", true, None),
    ("health", "HealthSample", "DEVICE_MONOTONIC", false, None),
    ("imu", "ImuSample", "DEVICE_MONOTONIC", true, Some("IMU")),
    (
        "interruption",
        "InterruptionEvent",
        "DEVICE_MONOTONIC",
        false,
        None,
    ),
    ("marker", "MarkerObservation", "ARKIT", true, None),
    ("mesh", "MeshUpdate", "ARKIT", true, None),
    (
        "rgb",
        "RgbFrame",
        "MEDIA_PRESENTATION",
        true,
        Some("RGB_VIDEO"),
    ),
    ("roomplan", "RoomPlanUpdate", "ARKIT", true, None),
    ("tracking_state", "TrackingState", "ARKIT", true, None),
];

fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidInventory)
    }
}
pub(super) fn hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
pub(super) fn identifier<'a>(text: &'a str, kind: &str) -> Result<&'a str, Error> {
    let parts: Vec<_> = text.split(':').collect();
    check(parts.len() == 5 && parts[0] == "hw" && parts[1] == "v2" && parts[2] == kind)?;
    check(
        parts[3..]
            .iter()
            .all(|part| hex(part, 32) && part.bytes().any(|b| b != b'0')),
    )?;
    Ok(parts[3])
}
pub(super) fn clock_id(text: &str) -> bool {
    text.strip_prefix("clock:").is_some_and(|id| {
        !id.is_empty()
            && id.len() <= 64
            && (id.as_bytes()[0].is_ascii_lowercase() || id.as_bytes()[0].is_ascii_digit())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    })
}

pub(super) fn validate(
    document: &AppInventoryDocument,
    profile: &InventoryProfile,
) -> Result<(), Error> {
    let site = identifier(&document.session_id, "session")?;
    check(
        identifier(&document.mcap_artifact_id, "artifact")? == site
            && hex(&document.mcap_sha256, 64)
            && (1..=profile.maximum_source_bytes).contains(&document.mcap_size_bytes)
            && document.mcap_privacy_label == "RESTRICTED",
    )?;
    originals(document, site, profile)?;
    if let Some(roots) = &document.source_lineage_sha256 {
        check(
            (1..=128).contains(&roots.len())
                && roots.iter().all(|root| hex(root, 64))
                && roots.windows(2).all(|pair| pair[0] < pair[1]),
        )?;
    }
    let mut streams = BTreeSet::new();
    for (channel, (topic, schema, domain, spatial, sensor)) in document.channels.iter().zip(TOPICS)
    {
        let metadata = &channel.metadata;
        check(
            channel.topic == format!("/homewalk/v2/{topic}")
                && channel.schema_name == format!("homewalk.v2.topics.v1.{schema}")
                && channel.message_encoding == "protobuf"
                && channel.sensor_kind.as_deref() == sensor
                && metadata.schema_version == "1.0.0"
                && metadata.session_id == document.session_id
                && metadata.clock_domain == domain
                && clock_id(&metadata.clock_id)
                && metadata.message_encoding == "protobuf"
                && metadata.privacy_label == "RESTRICTED"
                && metadata.homewalk_catalog_sha256 == document.catalog_sha256
                && metadata.homewalk_descriptor_set_sha256 == APP_DESCRIPTOR_SHA256
                && identifier(&metadata.stream_id, "stream")? == site
                && streams.insert(&metadata.stream_id)
                && metadata.frame_id.is_some() == spatial,
        )?;
        if let Some(frame) = &metadata.frame_id {
            check(identifier(frame, "frame")? == site)?;
        }
        for digest in [
            &metadata.privacy_label_sha256,
            &metadata.parent_receipt_sha256,
            &metadata.homewalk_capability_receipt_sha256,
            &metadata.homewalk_catalog_registration_receipt_sha256,
            &metadata.homewalk_consent_receipt_sha256,
        ] {
            check(hex(digest, 64))?;
        }
        check(metadata.applicability == "APPLICABLE" && metadata.degraded_state.is_empty())?;
        diagnostics(channel)?;
        if topic == "rgb" {
            check(channel.applicable_message_count_decimal > 0)?;
        }
        if topic == "interruption" {
            check(channel.message_count_decimal == 0)?;
        }
    }
    let mut clock_counts = BTreeMap::new();
    for clock in &document.clock_segments {
        check(
            clock_id(&clock.clock_id)
                && clock.segment_id_decimal > 0
                && clock.ticks_per_second_decimal > 0
                && TOPICS.iter().any(|row| row.2 == clock.domain)
                && document.channels.iter().any(|channel| {
                    channel.metadata.clock_id == clock.clock_id
                        && channel.metadata.clock_domain == clock.domain
                        && channel.message_count_decimal > 0
                }),
        )?;
        let count = clock_counts.entry(&clock.clock_id).or_insert(0_usize);
        *count += 1;
        if *count > 1024 || clock_counts.len() > 32 {
            return Err(Error::ResourceLimit);
        }
    }
    check(document.clock_segments.windows(2).all(|pair| {
        (&pair[0].clock_id, pair[0].segment_id_decimal)
            < (&pair[1].clock_id, pair[1].segment_id_decimal)
    }))
}

fn diagnostics(channel: &AppInventoryChannel) -> Result<(), Error> {
    check(channel.applicable_message_count_decimal <= channel.message_count_decimal)?;
    let values = [
        channel.maximum_source_uncertainty_ns_decimal,
        channel.maximum_session_uncertainty_ns_decimal,
        channel.first_session_time_ns_decimal,
        channel.last_session_time_ns_decimal,
    ];
    if channel.message_count_decimal == 0 {
        return check(values.iter().all(Option::is_none));
    }
    check(values.iter().all(Option::is_some))?;
    check(
        channel.first_session_time_ns_decimal <= channel.last_session_time_ns_decimal
            && channel
                .last_session_time_ns_decimal
                .is_some_and(|time| i64::try_from(time).is_ok()),
    )
}

fn originals(
    document: &AppInventoryDocument,
    site: &str,
    profile: &InventoryProfile,
) -> Result<(), Error> {
    let mut hashes = BTreeMap::new();
    let mut artifacts = BTreeMap::new();
    let mut total = 0_u64;
    for original in &document.original_files {
        let path = &original.relative_path;
        check(
            !path.is_empty()
                && path.len() <= 4096
                && (path.as_bytes()[0].is_ascii_lowercase() || path.as_bytes()[0].is_ascii_digit())
                && path
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._/-".contains(&b))
                && path
                    .split('/')
                    .all(|part| !part.is_empty() && !part.starts_with('.'))
                && hex(&original.original_sha256, 64)
                && hex(&original.stored_sha256, 64)
                && identifier(&original.artifact_id, "artifact")? == site,
        )?;
        match original.encoding.as_str() {
            "IDENTITY" => check(
                original.original_size_bytes > 0
                    && original.original_sha256 == original.stored_sha256,
            )?,
            "EMPTY_SOURCE_JSON_V1" => check(
                original.original_size_bytes == 0 && original.original_sha256 == EMPTY_SHA256,
            )?,
            _ => return Err(Error::InvalidInventory),
        }
        let binding = (
            &original.stored_sha256,
            original.original_size_bytes,
            &original.artifact_id,
            &original.encoding,
        );
        if let Some(previous) = hashes.insert(&original.original_sha256, binding) {
            check(previous == binding)?;
        }
        if let Some(previous) = artifacts.insert(&original.artifact_id, &original.original_sha256) {
            check(previous == &original.original_sha256)?;
        }
        total = total
            .checked_add(original.original_size_bytes)
            .ok_or(Error::ResourceLimit)?;
        if total > profile.maximum_source_bytes || hashes.len() > profile.maximum_original_hashes {
            return Err(Error::ResourceLimit);
        }
    }
    check(
        document
            .original_files
            .windows(2)
            .all(|pair| pair[0].relative_path < pair[1].relative_path),
    )?;
    for required in [
        "capture.acquisition-source.json",
        "capture.checkpoints",
        "capture.mcap",
        "capture.source-context.json",
        "capture.stopped-boundary.json",
        "capture.terminal.json",
    ] {
        check(
            document
                .original_files
                .iter()
                .any(|row| row.relative_path == required),
        )?;
    }
    let mcap = document
        .original_files
        .iter()
        .find(|row| row.relative_path == "capture.mcap")
        .ok_or(Error::InvalidInventory)?;
    check(
        mcap.original_sha256 == document.mcap_sha256
            && mcap.stored_sha256 == document.mcap_sha256
            && mcap.original_size_bytes == document.mcap_size_bytes
            && mcap.artifact_id == document.mcap_artifact_id
            && mcap.encoding == "IDENTITY",
    )
}
