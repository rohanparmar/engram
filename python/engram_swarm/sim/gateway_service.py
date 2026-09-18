"""Explicit v6 mobile battery exchange over the installed physical tuple."""

import math
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from .gateway_wire import uuid7
from .profiles import PhysicsError
from .controllers import CommandStatus

PROFILE = "engram.swarm-demo/execution-profile.v6"
COMMAND = "engram.swarm-demo/command.v6"
OBSERVATION = "engram.swarm-demo/observation.v6"


def qualify(config, binding, robots, require):
    from .composition import CARRIER_PROFILE_SHA256
    from .composition import construction_service_components

    require(
        (
            config.execution_profile_version == PROFILE
            or (
                config.execution_profile_version == "engram.swarm-demo/execution-profile.v7"
                and config.source_profile_sha256.hex() == CARRIER_PROFILE_SHA256
            )
        )
        and binding.HasField("service"),
        "SERVICE_PROFILE_REQUIRED",
    )
    q, request = binding.service, binding.request.battery_exchange
    components = construction_service_components(config.source_profile_sha256)
    require(
        not any(
            binding.HasField(name)
            for name in (
                "stage",
                "lift",
                "manipulation",
                "cooperative",
                "target_pose",
                "inspection",
            )
        )
        and robots[binding.robot_id].robot_name == "S1"
        and q.recipient_robot_id in robots
        and robots[q.recipient_robot_id].robot_name == "C1"
        and q.recipient_robot_id == request.recipient_robot_id
        and q.recipient_robot_name == "C1"
        and q.service_worker_name == "S1"
        and q.old_pack_name == "pack-C1"
        and q.replacement_pack_name == request.replacement_pack_name == "pack-spare-1"
        and q.depleted_cradle_name == request.depleted_cradle_name == "depleted-1"
        and q.service_bay_name == "service-bay-1"
        and q.sensor_name == "S1.battery-service"
        and q.postcheck_joint_name == "C1.lift.z"
        and q.layout_sha256.hex() == components["battery_layout"].sha256
        and q.sensor_profile_sha256 == config.mechanisms_profile_sha256
        and q.recipient_manifest_version
        and q.recipient_manifest_activation_generation > 0
        and len(q.recipient_manifest_sha256) == 32,
        "SERVICE_QUALIFICATION_BINDING",
    )
    require(
        0 < binding.max_duration_ticks <= 100000
        and 0 < q.max_wall_duration_ns <= 600_000_000_000
        and 0 < binding.max_speed_m_s <= 0.15
        and 100 <= q.stable_duration_ticks <= 5000
        and q.stable_duration_ticks < binding.max_duration_ticks
        and q.postcheck_return_position_m == 0
        and all(
            math.isfinite(v) and 0 < v <= cap
            for v, cap in (
                (q.position_tolerance_m, 0.01),
                (q.orientation_tolerance_rad, 0.03),
                (q.stopped_velocity_m_s, 0.02),
                (q.stopped_angular_velocity_rad_s, 0.03),
                (q.postcheck_position_tolerance_m, 0.005),
            )
        )
        and all(
            math.isfinite(v) and low <= v <= high
            for v, low, high in (
                (q.min_old_pack_support_force_n, 0.05, 39.24),
                (q.min_connector_contact_force_n, 0.05, 39.24),
                (q.postcheck_min_peak_position_m, 0.04, 0.05),
                (q.min_departure_distance_m, 0.75, 0.8),
            )
        ),
        "SERVICE_QUALIFICATION_BOUNDS",
    )
    return {
        f"robot.{UUID(bytes=q.recipient_robot_id)}",
        "mechanism.S1.arm",
        "mechanism.C1.lift",
        "asset.pack-C1",
        "asset.pack-spare-1",
        "service.service-bay-1",
        "cradle.depleted-1",
    }


def submit(owner, command):
    from engram_swarm.controllers.battery_service import ExchangeCommand

    request = command.request.battery_exchange
    return owner.world.submit_battery_exchange(
        ExchangeCommand(
            str(UUID(bytes=command.execution_id)),
            owner.robots[request.recipient_robot_id].robot_name,
            request.replacement_pack_name,
            request.depleted_cradle_name,
        )
    )


def status(owner, record, *, cancel):
    execution = str(UUID(bytes=record.command.execution_id))
    value = owner.world.battery_exchange_status()
    if value.execution_id != execution:
        raise PhysicsError("UNKNOWN_EXECUTION", "SERVICE_EXECUTION_BINDING")
    # The controller's absolute ceiling does not replace this command's bound.
    if record.native_accepted_tick is None:
        raise PhysicsError("UNKNOWN_EXECUTION", "SERVICE_ACCEPTANCE_UNAVAILABLE")
    if value.phase not in {"COMPLETED", "UNKNOWN", "FAILED", "STOPPED"} and (
        cancel
        or owner.world.tick - record.native_accepted_tick >= record.command.max_duration_ticks
    ):
        value = owner.world.cancel_battery_exchange(execution)
    phase = (
        value.phase if value.phase in {"COMPLETED", "UNKNOWN", "FAILED", "STOPPED"} else "STARTED"
    )
    return CommandStatus(
        execution, "S1", phase, value.reason, record.native_accepted_tick, value.tick
    )


def observation(owner, robot_id, common):
    records = [
        r
        for r in owner.grants.values()
        if r.submitted
        and r.command.robot_id == robot_id
        and r.command.request.WhichOneof("operation") == "battery_exchange"
    ]
    if not records:
        return None
    record = records[-1]
    q = owner.skills[record.command.binding_sha256].binding.service
    fields = {
        **common,
        "schema_version": OBSERVATION,
        "execution_id": record.command.execution_id,
        "source_profile_sha256": q.sensor_profile_sha256,
    }
    unavailable = wire.RobotObservation(
        **{**fields, "available": False}, observation_id=uuid7().bytes, sensor_name=q.sensor_name
    )
    try:
        values = owner.world.battery_service_reading()
    except PhysicsError:
        return unavailable
    # Isolation and replacement baselines do not exist before their measured
    # native transitions. Do not manufacture an available sample for that gap.
    if (
        any(
            values.get(name) is None
            for name in (
                "old_pack_at_isolation",
                "old_pack_current",
                "replacement_before",
                "replacement_current",
            )
        )
        or not values["installed_pack_name"]
    ):
        return unavailable
    values["recipient_robot_id"] = q.recipient_robot_id
    return wire.RobotObservation(
        **fields,
        observation_id=uuid7().bytes,
        sensor_name=q.sensor_name,
        battery_service=wire.BatteryServiceReadings(**values),
    )
