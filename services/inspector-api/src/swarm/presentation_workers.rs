//! Bounded public worker telemetry; no hidden accounting or physical verdicts.

use std::collections::BTreeSet;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use engram_core::demo::{PresentationSnapshot, PresentationWorker};
use serde_json::{json, Value};

use super::{valid_name, Binding, PresentationError as Error};

pub(super) fn valid_id(id: &[u8]) -> bool {
    id.len() == 16 && id[6] >> 4 == 7 && id[8] >> 6 == 2
}

fn bounded(value: f64, minimum: f64, maximum: f64) -> bool {
    value.is_finite() && (minimum..=maximum).contains(&value)
}

pub(super) fn validate(workers: &[PresentationWorker], binding: &Binding) -> Result<(), Error> {
    // Empty legacy producers remain readable, with the HUD explicitly unavailable.
    if workers.is_empty() {
        return Ok(());
    }
    if workers.len() != binding.robots.len() || workers.len() > 7 {
        return Err(Error::InvalidArgument);
    }
    let mut ids = BTreeSet::new();
    for worker in workers {
        let sample = worker.telemetry.as_ref().ok_or(Error::InvalidArgument)?;
        if binding.robots.get(&sample.robot_id) != Some(&sample.robot_name)
            || !ids.insert(&sample.robot_id)
            || !valid_name(&sample.role)
            || !worker.worker_actor_id.is_empty() && !valid_id(&worker.worker_actor_id)
        {
            return Err(Error::InvalidArgument);
        }
        if worker.task_name.is_empty() {
            if !worker.task_status.is_empty()
                || !worker.task_owner_robot_id.is_empty()
                || worker.assignment_fence != 0
            {
                return Err(Error::InvalidArgument);
            }
        } else if !valid_name(&worker.task_name)
            || !matches!(worker.task_status.as_str(), "RESERVED" | "RUNNING" | "OUTCOME_UNKNOWN")
            || !binding.robots.contains_key(&worker.task_owner_robot_id)
            || worker.assignment_fence == 0
        {
            return Err(Error::InvalidArgument);
        }
        if let Some(energy) = &sample.energy {
            if !valid_name(&energy.pack_name)
                || !bounded(energy.soc_fraction, 0.0, 1.0)
                || !bounded(energy.soc_error_fraction, 0.0, 1.0)
                || !bounded(energy.voltage_v, -1000.0, 1000.0)
                || !bounded(energy.voltage_error_v, 0.0, 1000.0)
                || !bounded(energy.current_a, -1e6, 1e6)
                || !bounded(energy.current_error_a, 0.0, 1e6)
            {
                return Err(Error::InvalidArgument);
            }
        }
        if let Some(custody) = &sample.custody {
            for name in [&custody.attached_part_name, &custody.supported_part_name] {
                if !name.is_empty() && !valid_name(name) {
                    return Err(Error::InvalidArgument);
                }
            }
        }
        if let Some(service) = &sample.service {
            if !valid_name(&service.execution_id)
                || !valid_name(&service.phase)
                || !service.reason.is_empty() && !valid_name(&service.reason)
            {
                return Err(Error::InvalidArgument);
            }
        }
    }
    Ok(())
}

pub(super) fn order(next: &PresentationSnapshot, prior: &PresentationSnapshot) -> Result<(), Error> {
    let same_time = next.time == prior.time;
    if next.workers.len() != prior.workers.len() {
        return Err(Error::StaleRevision);
    }
    for (next, prior) in next.workers.iter().zip(&prior.workers) {
        let a = next.telemetry.as_ref().ok_or(Error::InvalidArgument)?;
        let b = prior.telemetry.as_ref().ok_or(Error::InvalidArgument)?;
        if a.robot_id != b.robot_id
            || a.robot_name != b.robot_name
            || a.role != b.role
            || a.parked_replacement != b.parked_replacement
            || same_time && a != b
        {
            return Err(Error::StaleRevision);
        }
    }
    if next.cursor == prior.cursor
        && next.workers.iter().zip(&prior.workers).any(|(a, b)| {
            a.worker_actor_id != b.worker_actor_id
                || a.task_name != b.task_name
                || a.task_status != b.task_status
                || a.task_owner_robot_id != b.task_owner_robot_id
                || a.assignment_fence != b.assignment_fence
        })
    {
        return Err(Error::StaleRevision);
    }
    Ok(())
}

pub(super) fn serialize(worker: &PresentationWorker) -> Result<Value, Error> {
    let sample = worker.telemetry.as_ref().ok_or(Error::InvalidArgument)?;
    let mut telemetry = json!({
        "robotId": STANDARD.encode(&sample.robot_id), "robotName": sample.robot_name,
        "role": sample.role, "parkedReplacement": sample.parked_replacement,
    });
    if let Some(energy) = &sample.energy {
        telemetry["energy"] = json!({
            "packName": energy.pack_name, "socFraction": energy.soc_fraction,
            "socErrorFraction": energy.soc_error_fraction, "voltageV": energy.voltage_v,
            "voltageErrorV": energy.voltage_error_v, "currentA": energy.current_a,
            "currentErrorA": energy.current_error_a,
        });
    }
    if let Some(custody) = &sample.custody {
        telemetry["custody"] = json!({
            "attachedPartName": custody.attached_part_name,
            "supportedPartName": custody.supported_part_name,
        });
    }
    if let Some(service) = &sample.service {
        telemetry["service"] = json!({
            "executionId": service.execution_id, "phase": service.phase, "reason": service.reason,
        });
    }
    Ok(json!({
        "telemetry": telemetry, "workerActorId": STANDARD.encode(&worker.worker_actor_id),
        "taskName": worker.task_name, "taskStatus": worker.task_status,
        "taskOwnerRobotId": STANDARD.encode(&worker.task_owner_robot_id),
        "assignmentFence": worker.assignment_fence.to_string(),
    }))
}
