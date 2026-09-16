//! Complete original message traversal, catalog and declared diagnostic correlations.

use super::{archive::View, array, check, digest, inventory_error, sha, text, Error};
use engram_core::homewalk_app_inventory::{
    decode_app_frame_dimensions, decode_app_message_header, decode_app_rgb_frame,
    AppInventoryChannel, AppInventoryDocument, AppTopicHeaderDocument, APP_DESCRIPTOR_SHA256,
};
use engram_mcap_adapter::{
    visit_indexed_messages, AdapterByteSha256, IndexError, IndexLimits, MessageVisitError,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Diagnostics {
    count: u64,
    applicable: u64,
    source_uncertainty: Option<u64>,
    session_uncertainty: Option<u64>,
    first: Option<u64>,
    last: Option<u64>,
    sequence: Option<u32>,
    dimensions: Option<(u32, u32)>,
}

#[allow(
    clippy::too_many_lines,
    reason = "one complete original-message traversal followed by exact declared-inventory comparison"
)]
pub(super) fn verify(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
    limits: &IndexLimits,
    lineage_groups: usize,
) -> Result<(), Error> {
    let (_, original) = view.role("EVIDENCE_LOG")?;
    let mut diagnostics: [Diagnostics; 15] = std::array::from_fn(|_| Diagnostics::default());
    let streams: BTreeMap<_, _> = inventory
        .channels
        .iter()
        .enumerate()
        .map(|(i, row)| (row.metadata.stream_id.as_str(), i))
        .collect();
    let mut channel_bindings = BTreeMap::new();
    let mut clocks = BTreeMap::new();
    let mut prior_order = None;
    let mut first_rgb = None;
    let index = visit_indexed_messages(original, AdapterByteSha256::from_bytes(digest(&inventory.mcap_sha256)?),
        &bounded_limits(limits, view.bounded), |fact, body| {
            let header = decode_app_message_header(body, limits.max_message_bytes.try_into().unwrap_or(usize::MAX)).map_err(inventory_error)?;
            let native = header.document();
            let row_index = *streams.get(native.stream_id).ok_or(Error::InvalidDocument)?;
            let row = &inventory.channels[row_index];
            if body.len() > maximum_payload(&row.topic)? {
                return Err(Error::ResourceLimit);
            }
            header_matches(row, native)?;
            check(native.producer_sequence == u64::from(fact.sequence)
                && u64::try_from(native.session_time.time_ns).ok() == Some(fact.log_time_ns))?;
            if let Some(previous) = channel_bindings.insert(fact.channel_id, row_index) { check(previous == row_index)?; }
            let order = (fact.log_time_ns, fact.publish_time_ns, fact.channel_id, fact.sequence);
            check(prior_order.is_none_or(|previous| previous <= order))?;
            prior_order = Some(order);
            let stats = &mut diagnostics[row_index];
            check(stats.sequence.is_none_or(|previous| previous < fact.sequence))?;
            stats.sequence = Some(fact.sequence);
            stats.count += 1;
            stats.applicable += u64::from(native.applicability == "APPLICABLE");
            // Compare the producer's proto3 diagnostic projection only. The
            // original header still preserves absent uncertainty as None; this
            // numeric default is never a measurement-quality or world-time fact.
            stats.source_uncertainty = Some(stats.source_uncertainty.unwrap_or(0).max(native.source_time.uncertainty_ns.unwrap_or(0)));
            stats.session_uncertainty = Some(stats.session_uncertainty.unwrap_or(0).max(native.session_time.uncertainty_ns.unwrap_or(0)));
            stats.first.get_or_insert(fact.log_time_ns);
            stats.last = Some(fact.log_time_ns);
            let clock_key = (native.source_time.clock_id.to_owned(), native.source_time.segment_id);
            let clock_value = (native.source_time.domain.to_owned(), native.source_time.ticks_per_second);
            if let Some(previous) = clocks.insert(clock_key, clock_value.clone()) { check(previous == clock_value)?; }
            if native.applicability == "APPLICABLE" {
                let dimensions = match row.topic.as_str() {
                    "/homewalk/v2/rgb" => {
                        let rgb = decode_app_rgb_frame(body, 64 * 1_048_576).map_err(inventory_error)?;
                        if first_rgb.is_none() {
                            let extracted = json!({"schema_version":"homewalk.mcap-rgb-extraction/v1",
                                "mcap_sha256":inventory.mcap_sha256, "stream_id":native.stream_id,
                                "producer_sequence_decimal":native.producer_sequence.to_string(),
                                "topic_header_protobuf_sha256":sha(header.original_wire()), "protobuf_sha256":sha(body),
                                "payload_sha256":sha(rgb.payload()), "selector":"FIRST_APPLICABLE_RGB_IN_VERIFIED_MCAP_ORDER",
                                "independent_evidence_root":false});
                            view.check_rgb_bytes(body, rgb.payload(), &extracted)?;
                            first_rgb = Some(extracted);
                        }
                        Some((rgb.width(), rgb.height()))
                    },
                    "/homewalk/v2/depth" | "/homewalk/v2/confidence" => Some(decode_app_frame_dimensions(body, 64 * 1_048_576).map_err(inventory_error)?),
                    _ => None,
                };
                if let Some(dimensions) = dimensions {
                    if row.sensor_kind.is_some() { check(stats.dimensions.is_none_or(|previous| previous == dimensions))?; }
                    stats.dimensions = Some(dimensions);
                }
            }
            Ok::<_, Error>(())
        }).map_err(|error| match error {
            MessageVisitError::VisitorRejected(error) => error,
            MessageVisitError::SourceRejected(IndexError::LimitExceeded(_)) => Error::ResourceLimit,
            _ => Error::InvalidDocument,
        })?;
    check(first_rgb.is_some())?;
    let schemas: BTreeMap<_, _> = index
        .schemas
        .iter()
        .map(|schema| (schema.id, schema))
        .collect();
    let channels: BTreeMap<_, _> = index
        .channels
        .iter()
        .map(|channel| (channel.id, channel))
        .collect();
    check(channels.len() == 15 && schemas.len() == 15)?;
    let mut seen_topics = BTreeSet::new();
    for channel in channels.values() {
        let row_index = inventory
            .channels
            .iter()
            .position(|row| row.topic == channel.topic)
            .ok_or(Error::InvalidDocument)?;
        let row = &inventory.channels[row_index];
        let schema = schemas
            .get(&channel.schema_id)
            .ok_or(Error::InvalidDocument)?;
        check(
            seen_topics.insert(&channel.topic)
                && schema.name == row.schema_name
                && schema.encoding == "protobuf"
                && schema.data_byte_sha256.as_bytes() == &digest(APP_DESCRIPTOR_SHA256)?
                && channel.message_encoding == row.message_encoding
                && serde_json::to_value(&channel.metadata).map_err(|_| Error::InvalidDocument)?
                    == serde_json::to_value(&row.metadata).map_err(|_| Error::InvalidDocument)?,
        )?;
        check(
            channel_bindings
                .get(&channel.id)
                .is_none_or(|binding| *binding == row_index),
        )?;
        registration_matches(row)?;
        let stats = &diagnostics[row_index];
        check(
            stats.count == row.message_count_decimal
                && stats.applicable == row.applicable_message_count_decimal
                && stats.source_uncertainty == row.maximum_source_uncertainty_ns_decimal
                && stats.session_uncertainty == row.maximum_session_uncertainty_ns_decimal
                && stats.first == row.first_session_time_ns_decimal
                && stats.last == row.last_session_time_ns_decimal,
        )?;
    }
    let declared_clocks: BTreeMap<_, _> = inventory
        .clock_segments
        .iter()
        .map(|clock| {
            (
                (clock.clock_id.clone(), clock.segment_id_decimal),
                (clock.domain.clone(), clock.ticks_per_second_decimal),
            )
        })
        .collect();
    check(clocks == declared_clocks)?;
    manifest_views(view, inventory, &diagnostics)?;
    super::terminal::verify(view, inventory, &index, lineage_groups)
}

fn maximum_payload(topic: &str) -> Result<usize, Error> {
    // Pinned 8f generated/Swift catalog caps cover the whole original protobuf.
    // The receiver retains its separate 64 MiB individual-message ceiling.
    Ok(
        match topic
            .strip_prefix("/homewalk/v2/")
            .ok_or(Error::InvalidDocument)?
        {
            "camera/intrinsics" | "camera/pose" | "imu" | "tracking_state" => 65_536,
            "consent" => 262_144,
            "health" | "interruption" | "marker" => 1_048_576,
            "audio" | "hand_pose" => 4_194_304,
            "confidence" => 16_777_216,
            "roomplan" => 67_108_864,
            "depth" | "rgb" => 134_217_728,
            "mesh" => 268_435_456,
            _ => return Err(Error::InvalidDocument),
        },
    )
}

fn header_matches(
    row: &AppInventoryChannel,
    header: &AppTopicHeaderDocument<'_>,
) -> Result<(), Error> {
    let metadata = &row.metadata;
    check(
        header.session_id == metadata.session_id
            && header.stream_id == metadata.stream_id
            && header.frame_id == metadata.frame_id.as_deref()
            && header.privacy_label == metadata.privacy_label
            && header.privacy_label_sha256 == metadata.privacy_label_sha256
            && header.source_time.clock_id == metadata.clock_id
            && header.source_time.domain == metadata.clock_domain,
    )?;
    if row.topic == "/homewalk/v2/rgb" {
        // Pinned MCAPWriter checks this RGB parent equality. Its additional
        // lineage membership rule below applies only to non-RGB messages.
        check(header.parent_receipt_sha256 == metadata.parent_receipt_sha256)?;
    } else {
        for parent in [
            header.parent_receipt_sha256,
            header.session_time.mapping_receipt_sha256,
            metadata.parent_receipt_sha256.as_str(),
            metadata.homewalk_consent_receipt_sha256.as_str(),
        ] {
            check(header.parent_lineage_sha256.contains(&parent))?;
        }
    }
    Ok(())
}

fn registration_matches(row: &AppInventoryChannel) -> Result<(), Error> {
    let metadata = &row.metadata;
    let scope = metadata
        .session_id
        .split(':')
        .nth(3)
        .ok_or(Error::InvalidDocument)?;
    let stream_token = sha(format!("live-stream\u{1f}{}", row.topic).as_bytes());
    check(metadata.stream_id == format!("hw:v2:stream:{scope}:{}", &stream_token[..32]))?;
    let topic = row
        .topic
        .strip_prefix("/homewalk/v2/")
        .ok_or(Error::InvalidDocument)?;
    let clock = match topic {
        "audio" => "clock:avfoundation-audio-sample-time",
        "imu" => "clock:ios.coremotion.device-uptime",
        "consent" | "health" | "interruption" => "clock:ios.device.monotonic",
        "rgb" | "depth" | "confidence" => "clock:ios.avfoundation.presentation",
        _ => "clock:ios.arkit.frame-timestamp",
    };
    check(metadata.clock_id == clock)?;
    if let Some(frame) = &metadata.frame_id {
        let group = match topic {
            "camera/pose" | "tracking_state" => "/homewalk/v2/camera-pose-tracking-pair",
            "depth" | "confidence" => "/homewalk/v2/depth-confidence-pair",
            _ => &row.topic,
        };
        let token = sha(format!("live-frame\u{1f}{group}").as_bytes());
        check(*frame == format!("hw:v2:frame:{scope}:{}", &token[..32]))?;
    }
    let parent = sha([
        "homewalk-live-channel-registration-v1",
        &metadata.session_id,
        &row.topic,
        &metadata.stream_id,
        metadata.frame_id.as_deref().unwrap_or(""),
        &row.schema_name,
        &metadata.clock_domain,
        "HOMEWALK_MANIFEST_CLOCK_NAMES_V1",
        clock,
    ]
    .join("\u{1f}")
    .as_bytes());
    let catalog = sha([
        "homewalk-live-catalog-registration-v1",
        &metadata.session_id,
        &metadata.homewalk_catalog_sha256,
        &metadata.homewalk_descriptor_set_sha256,
        &metadata.homewalk_consent_receipt_sha256,
    ]
    .join("\u{1f}")
    .as_bytes());
    check(
        parent == metadata.parent_receipt_sha256
            && catalog == metadata.homewalk_catalog_registration_receipt_sha256,
    )
}

fn manifest_views(
    view: &View<'_, '_>,
    inventory: &AppInventoryDocument,
    diagnostics: &[Diagnostics; 15],
) -> Result<(), Error> {
    let mut streams = BTreeMap::new();
    for (row, stats) in inventory.channels.iter().zip(diagnostics) {
        if let Some(sensor) = &row.sensor_kind {
            if stats.applicable > 0 {
                let resolution = stats
                    .dimensions
                    .map(|(width, height)| json!({"width_pixels":width,"height_pixels":height}));
                streams.insert(row.metadata.stream_id.as_str(), json!({"applicability":"APPLICABLE", "artifact_id":null,
                    "clock_id":row.metadata.clock_id, "codec":null, "degraded_state":null, "expected_rate_hz":null,
                    "kind":sensor, "media_type":"application/x-protobuf", "required_capability":sensor,
                    "resolution":resolution, "stream_id":row.metadata.stream_id}));
            }
        }
    }
    let actual_streams: BTreeMap<_, _> = array(&view.manifest["streams"])?
        .iter()
        .map(|stream| Ok((text(&stream["stream_id"])?, stream.clone())))
        .collect::<Result<_, Error>>()?;
    check(
        actual_streams.len() == array(&view.manifest["streams"])?.len()
            && streams == actual_streams,
    )?;
    let capabilities: BTreeSet<_> = streams
        .values()
        .map(|row| text(&row["kind"]))
        .collect::<Result<_, _>>()?;
    check(view.manifest["capabilities"] == json!(capabilities) && view.manifest["models"] == json!([])
        && view.manifest["status"] == "PARTIAL" && view.manifest["interruptions"] == json!([])
        && view.manifest["applicability"] == "DEGRADED"
        && view.manifest["degraded_state"] == "SENSOR_VIEW_METADATA; COMPLETE_SOURCE_CHANNELS_RETAINED; NO_METRIC_OR_SEMANTIC_QUALIFICATION")?;
    let mut clocks: BTreeMap<&str, Value> = BTreeMap::new();
    for clock in &inventory.clock_segments {
        let entry = clocks.entry(&clock.clock_id).or_insert_with(|| {
            json!({"clock_id":clock.clock_id,
            "domain":clock.domain, "segments":[]})
        });
        entry["segments"]
            .as_array_mut()
            .ok_or(Error::InvalidDocument)?
            .push(json!({
            "calibration_receipt_sha256":null, "segment_id":clock.segment_id_decimal,
            "ticks_per_second":clock.ticks_per_second_decimal, "wrap_modulus_ticks":null}));
    }
    check(view.manifest["clocks"] == Value::Array(clocks.into_values().collect()))
}

fn bounded_limits(requested: &IndexLimits, bounded: bool) -> IndexLimits {
    let complete_bytes = if bounded {
        512 * 1_048_576
    } else {
        64 * 1_048_576
    };
    IndexLimits {
        max_file_bytes: requested.max_file_bytes.min(complete_bytes),
        max_record_bytes: requested.max_record_bytes.min(67_108_864),
        max_chunks: requested.max_chunks.min(65_536),
        max_decoded_chunk_bytes: requested.max_decoded_chunk_bytes.min(67_108_864),
        max_total_decoded_chunk_bytes: requested.max_total_decoded_chunk_bytes.min(complete_bytes),
        max_schema_records: requested.max_schema_records.min(4096),
        max_schema_bytes: requested.max_schema_bytes.min(16_777_216),
        max_channel_records: requested.max_channel_records.min(65_535),
        max_message_records: requested.max_message_records.min(1_000_000),
        // The adapter charges all message payloads to this aggregate budget.
        // Individual records and decoded native messages still cap at 64 MiB.
        max_message_bytes: requested.max_message_bytes.min(complete_bytes),
        max_metadata_records: requested.max_metadata_records.min(65_536),
        max_metadata_bytes: requested.max_metadata_bytes.min(16_777_216),
        max_string_bytes: requested.max_string_bytes.min(4096),
        max_attachment_records: requested.max_attachment_records.min(65_536),
    }
}
