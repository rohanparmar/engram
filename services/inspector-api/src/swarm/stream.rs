//! Complete protobuf-JSON frames; the browser never supplies state or time.

use std::collections::BTreeSet;
use std::future::Future as _;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use engram_core::demo::{MissionPhase, PresentationSnapshot, RunMode, SourceKind};
use serde_json::json;
use tokio::sync::{watch, OwnedSemaphorePermit};
use tokio_stream::{wrappers::WatchStream, Stream};

use super::{Binding, PresentationError as Error, PresentationPublisher};

pub(super) struct Published {
    json: String,
    snapshot: PresentationSnapshot,
}

impl PresentationPublisher {
    /// Publish a complete trusted observation; this grants no execution authority.
    /// The caller leaves `presentation_sequence` zero; this publisher assigns it.
    /// # Errors
    /// Rejects missing/mismatched identities or an unavailable publisher lock.
    pub fn publish(&self, mut snapshot: PresentationSnapshot) -> Result<(), Error> {
        validate(&snapshot, &self.binding)?;
        snapshot
            .bodies
            .sort_unstable_by(|left, right| left.body_name.cmp(&right.body_name));
        snapshot.workers.sort_unstable_by(|left, right| {
            left.telemetry.as_ref().map(|t| &t.robot_id)
                .cmp(&right.telemetry.as_ref().map(|t| &t.robot_id))
        });
        let frames = self.frames.lock().map_err(|_| Error::DependencyFailed)?;
        let previous = frames.borrow().clone();
        snapshot.presentation_sequence = if let Some(previous) = previous {
            validate_order(&snapshot, &previous.snapshot)?;
            previous
                .snapshot
                .presentation_sequence
                .checked_add(1)
                .ok_or(Error::ResourceBusy)?
        } else {
            1
        };
        let json = serialize(&snapshot)?;
        if json.len() > 1_048_576 {
            return Err(Error::InvalidArgument);
        }
        frames.send_replace(Some(Arc::new(Published { json, snapshot })));
        Ok(())
    }
}

fn validate_order(next: &PresentationSnapshot, prior: &PresentationSnapshot) -> Result<(), Error> {
    super::presentation_workers::order(next, prior)?;
    let time = next.time.as_ref().ok_or(Error::InvalidArgument)?;
    let previous = prior.time.as_ref().ok_or(Error::InvalidArgument)?;
    if next.mode != prior.mode
        || next.source_kind != prior.source_kind
        || time.dt_numerator != previous.dt_numerator
        || time.dt_denominator != previous.dt_denominator
        || next.energy_multiplier.to_bits() != prior.energy_multiplier.to_bits()
        || next.wear_multiplier.to_bits() != prior.wear_multiplier.to_bits()
    {
        return Err(Error::InvalidArgument);
    }
    if next.cursor < prior.cursor
        || time.epoch < previous.epoch
        || time.epoch == previous.epoch && time.tick < previous.tick
        || (time.epoch, time.tick) == (previous.epoch, previous.tick) && next.bodies != prior.bodies
        || next.cursor == prior.cursor && next.mission_phase != prior.mission_phase
    {
        return Err(Error::StaleRevision);
    }
    Ok(())
}

fn validate(frame: &PresentationSnapshot, binding: &Binding) -> Result<(), Error> {
    super::presentation_workers::validate(&frame.workers, binding)?;
    let time = frame.time.as_ref().ok_or(Error::InvalidArgument)?;
    if frame.schema_version != "engram.swarm-demo/presentation.v1"
        || frame.scope.as_ref() != Some(&binding.scope)
        || frame.scene_sha256 != binding.scene_sha256
        || frame.configuration_sha256 != binding.configuration_sha256
        || frame.presentation_sequence != 0
        || frame.source_kind != binding.source_kind
        || time.run_id != binding.scope.run_id
        || time.dt_numerator == 0
        || time.dt_denominator == 0
        || !matches!(
            RunMode::try_from(frame.mode),
            Ok(RunMode::Deterministic | RunMode::Live | RunMode::Replay)
        )
        || !matches!(
            SourceKind::try_from(frame.source_kind),
            Ok(SourceKind::Authored | SourceKind::Generated | SourceKind::MixedDeclared)
        )
        || frame.mission_phase == 0
        || MissionPhase::try_from(frame.mission_phase).is_err()
        || !frame.energy_multiplier.is_finite()
        || frame.energy_multiplier <= 0.0
        || !frame.wear_multiplier.is_finite()
        || frame.wear_multiplier <= 0.0
        || frame.bodies.len() != binding.body_names.len()
        || frame.events.len() > 128
    {
        return Err(Error::InvalidArgument);
    }
    let mut names = BTreeSet::new();
    for body in &frame.bodies {
        if !binding.body_names.contains(&body.body_name) || !names.insert(&body.body_name) {
            return Err(Error::InvalidArgument);
        }
        let pose = body.pose.ok_or(Error::InvalidArgument)?;
        let position = [pose.x_m, pose.y_m, pose.z_m];
        let rotation = [pose.qx, pose.qy, pose.qz, pose.qw];
        if position
            .iter()
            .any(|value| !value.is_finite() || value.abs() > 100_000.0)
            || rotation.iter().any(|value| !value.is_finite())
            || (rotation
                .iter()
                .map(|value| value * value)
                .sum::<f64>()
                .sqrt()
                - 1.0)
                .abs()
                > 1e-6
        {
            return Err(Error::InvalidArgument);
        }
    }
    for event in &frame.events {
        if event.cursor > frame.cursor
            || !display_text(&event.kind, 128)
            || !display_text(&event.summary, 2048)
            || !event.subject_name.is_empty() && !display_text(&event.subject_name, 128)
        {
            return Err(Error::InvalidArgument);
        }
    }
    Ok(())
}

fn display_text(text: &str, maximum: usize) -> bool {
    !text.is_empty() && text.len() <= maximum && text.chars().all(|character| character >= ' ')
}

pub(super) fn response(
    frames: watch::Receiver<Option<Arc<Published>>>,
    revoked: watch::Receiver<bool>,
    expires_at: Instant,
    slot: OwnedSemaphorePermit,
) -> Response {
    Sse::new(SessionFrames {
        frames: WatchStream::new(frames),
        revoked: WatchStream::new(revoked),
        deadline: Box::pin(tokio::time::sleep_until(expires_at.into())),
        ended: false,
        _slot: slot,
    })
    .into_response()
}

// Poll revocation/deadline before the next frame. Both wake an idle connection;
// authorization is not deferred until another physics update happens to arrive.
struct SessionFrames {
    frames: WatchStream<Option<Arc<Published>>>,
    revoked: WatchStream<bool>,
    deadline: Pin<Box<tokio::time::Sleep>>,
    ended: bool,
    _slot: OwnedSemaphorePermit,
}

impl Stream for SessionFrames {
    type Item = Result<Event, std::convert::Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        if self.ended || self.deadline.as_mut().poll(cx).is_ready() {
            self.ended = true;
            return Poll::Ready(None);
        }
        loop {
            match Pin::new(&mut self.revoked).poll_next(cx) {
                Poll::Ready(Some(false)) => {}
                Poll::Ready(Some(true) | None) => {
                    self.ended = true;
                    return Poll::Ready(None);
                }
                Poll::Pending => break,
            }
        }
        match Pin::new(&mut self.frames).poll_next(cx) {
            Poll::Ready(Some(Some(frame))) => Poll::Ready(Some(Ok(Event::default()
                .event("snapshot")
                .id(frame.snapshot.cursor.to_string())
                .data(&frame.json)))),
            Poll::Ready(Some(None) | None) => {
                self.ended = true;
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

fn serialize(frame: &PresentationSnapshot) -> Result<String, Error> {
    let scope = frame.scope.as_ref().ok_or(Error::InvalidArgument)?;
    let time = frame.time.as_ref().ok_or(Error::InvalidArgument)?;
    let mode = RunMode::try_from(frame.mode).map_err(|_| Error::InvalidArgument)?;
    let phase = MissionPhase::try_from(frame.mission_phase).map_err(|_| Error::InvalidArgument)?;
    let source = SourceKind::try_from(frame.source_kind).map_err(|_| Error::InvalidArgument)?;
    let bodies = frame
        .bodies
        .iter()
        .map(|body| {
            let pose = body.pose.ok_or(Error::InvalidArgument)?;
            Ok(json!({"bodyName": body.body_name, "pose": {
                "xM": pose.x_m, "yM": pose.y_m, "zM": pose.z_m,
                "qx": pose.qx, "qy": pose.qy, "qz": pose.qz, "qw": pose.qw,
            }}))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(json!({
        "schemaVersion": frame.schema_version,
        "scope": {"tenantId": STANDARD.encode(&scope.tenant_id), "siteId": STANDARD.encode(&scope.site_id),
            "missionId": STANDARD.encode(&scope.mission_id), "runId": STANDARD.encode(&scope.run_id), "purpose": scope.purpose},
        "time": {"runId": STANDARD.encode(&time.run_id), "epoch": time.epoch.to_string(), "tick": time.tick.to_string(),
            "dtNumerator": time.dt_numerator, "dtDenominator": time.dt_denominator},
        "mode": mode.as_str_name(), "sceneSha256": STANDARD.encode(&frame.scene_sha256),
        "configurationSha256": STANDARD.encode(&frame.configuration_sha256),
        "cursor": frame.cursor.to_string(), "presentationSequence": frame.presentation_sequence.to_string(),
        "bodies": bodies, "missionPhase": phase.as_str_name(),
        "simulatedBodyCount": frame.simulated_body_count, "activeRobotCount": frame.active_robot_count,
        "parkedRobotCount": frame.parked_robot_count, "logicalAgentCount": frame.logical_agent_count,
        "activeModelCalls": frame.active_model_calls, "sourceKind": source.as_str_name(),
        "energyMultiplier": frame.energy_multiplier, "wearMultiplier": frame.wear_multiplier,
        "workers": frame.workers.iter().map(super::presentation_workers::serialize)
            .collect::<Result<Vec<_>, Error>>()?,
        "events": frame.events.iter().map(|event| json!({"cursor": event.cursor.to_string(), "kind": event.kind,
            "summary": event.summary, "subjectName": event.subject_name})).collect::<Vec<_>>()
    }).to_string())
}
