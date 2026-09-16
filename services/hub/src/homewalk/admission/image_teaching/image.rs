//! Exact original RGB narrowing within an already enforced source selector.
use super::Error;
use engram_core::{homewalk_app_inventory::decode_app_rgb_frame, proto::HomewalkTeachingImage};
use engram_mcap_adapter::{
    projection::{ExactMcapProjection, ExactMessageCoordinate},
    visit_indexed_messages,
};
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests;

/// Original native clock/coordinate data, never a calibration or permission receipt.
pub struct ImageLineage {
    pub coordinate: ExactMessageCoordinate,
    pub clocks: serde_json::Value,
}

pub(super) async fn verify(
    projection: ExactMcapProjection,
    image: HomewalkTeachingImage,
) -> Result<ExactMessageCoordinate, Error> {
    verify_many(projection, vec![image])
        .await?
        .pop()
        .map(|v| v.coordinate)
        .ok_or(Error::AccessDenied)
}

pub(in crate::homewalk::admission) async fn verify_many(
    projection: ExactMcapProjection,
    images: Vec<HomewalkTeachingImage>,
) -> Result<Vec<ImageLineage>, Error> {
    if images.is_empty() || images.len() > 32 {
        return Err(Error::InvalidEnvelope);
    }
    let permit = super::super::native::EVIDENCE_WORK
        .acquire()
        .await
        .map_err(|_| Error::Database)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut selected = images.iter().map(|_| None).collect::<Vec<_>>();
        let mut position = 0_usize;
        let index = visit_indexed_messages(&projection.bytes, projection.byte_integrity_sha256,
            &super::super::native_evidence::SOURCE_INDEX_LIMITS, |fact, wire| {
                let original = projection.source_coordinates.get(position).ok_or(Error::AccessDenied)?;
                position += 1;
                if original.data_byte_sha256 != fact.data_byte_sha256 || original.channel_id != fact.channel_id
                    || original.sequence != fact.sequence || original.log_time_ns != fact.log_time_ns
                    || original.publish_time_ns != fact.publish_time_ns || original.data_bytes != fact.data_bytes {
                    return Err(Error::AccessDenied);
                }
                for (image, selected) in images.iter().zip(&mut selected) {
                    if fact.data_byte_sha256.as_bytes().as_slice() != image.message_wire_sha256 { continue; }
                    let frame = decode_app_rgb_frame(wire, 67_108_864).map_err(|_| Error::AccessDenied)?;
                    if selected.is_some() || frame.width() != image.width || frame.height() != image.height
                        || frame.payload_sha256().as_slice() != image.pixel_payload_sha256
                        || Sha256::digest(frame.header().original_wire()).as_slice() != image.header_wire_sha256 {
                        return Err(Error::AccessDenied);
                    }
                    let header = frame.header().document();
                    if header.applicability != "APPLICABLE" {
                        return Err(Error::AccessDenied);
                    }
                    let source = &header.source_time;
                    let session = &header.session_time;
                    *selected = Some(ImageLineage { coordinate: original.clone(), clocks: serde_json::json!({
                        "source_time": {"domain":source.domain,"clock_id":source.clock_id,
                            "segment_id":source.segment_id.to_string(),"ticks":source.ticks.to_string(),
                            "ticks_per_second":source.ticks_per_second.to_string(),
                            "uncertainty_ns":source.uncertainty_ns.map(|v|v.to_string()),
                            "wrap_modulus_ticks":source.wrap_modulus_ticks.map(|v|v.to_string()),
                            "wrap_count":source.wrap_count.map(|v|v.to_string()),
                            "wall_time_label_rfc3339":source.wall_time_label_rfc3339,
                            "leap_second_label":source.leap_second_label},
                        "session_time":{"time_ns":session.time_ns.to_string(),
                            "uncertainty_ns":session.uncertainty_ns.map(|v|v.to_string()),
                            "mapping_receipt_sha256":session.mapping_receipt_sha256},
                        "parent_lineage_sha256":header.parent_lineage_sha256,
                        "parent_receipt_sha256":header.parent_receipt_sha256
                    }) });
                }
                Ok::<_, Error>(())
            }).map_err(|_| Error::AccessDenied)?;
        if position != projection.source_coordinates.len() { return Err(Error::AccessDenied); }
        let selected = selected.into_iter().map(|v| v.ok_or(Error::AccessDenied))
            .collect::<Result<Vec<_>, _>>()?;
        for image in &selected {
            let channel = index.channels.iter().find(|channel| channel.id == image.coordinate.channel_id)
                .ok_or(Error::AccessDenied)?;
            let schema = index.schemas.iter().find(|schema| schema.id == channel.schema_id)
                .ok_or(Error::AccessDenied)?;
            if channel.topic != "/homewalk/v2/rgb" || channel.message_encoding != "protobuf"
                || schema.name != "homewalk.v2.topics.v1.RgbFrame" || schema.encoding != "protobuf" {
                return Err(Error::AccessDenied);
            }
        }
        Ok(selected)
    }).await.map_err(|_| Error::Database)?
}
