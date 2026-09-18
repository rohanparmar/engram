"""Frozen full-profile read-only inspection; success requires signed sensor evidence."""

import math
from engram.demo.v1 import swarm_pb2 as wire
from .controllers import CommandStatus
from .gateway_wire import uuid7
from .profiles import PhysicsError


def qualify(config, construction, binding, robots, require):
    from .composition import (
        FULL_PROFILE_SHA256,
        FULL_V12_PROFILE_SHA256,
        FULL_V13_PROFILE_SHA256,
        FULL_V15_PROFILE_SHA256,
        FULL_V16_PROFILE_SHA256,
        FULL_V17_PROFILE_SHA256,
        FULL_V19_PROFILE_SHA256,
        FULL_V20_PROFILE_SHA256,
        NAVIGATION_PROFILE_SHA256,
        CARRIER_PROFILES,
        CARRIER_BASE_PROFILE_SHA256,
        FULL_PROFILES,
        installed_full_routes,
    )

    q = binding.inspection
    require(
        (config.execution_profile_version, config.source_profile_sha256.hex())
        in {
            *(
                ("engram.swarm-demo/execution-profile.v6", digest)
                for digest in {
                    FULL_V12_PROFILE_SHA256,
                    FULL_V13_PROFILE_SHA256,
                    FULL_V15_PROFILE_SHA256,
                    FULL_V16_PROFILE_SHA256,
                    FULL_V17_PROFILE_SHA256,
                    FULL_V19_PROFILE_SHA256,
                    FULL_V20_PROFILE_SHA256,
                    FULL_PROFILE_SHA256,
                    NAVIGATION_PROFILE_SHA256,
                }
            ),
            *(("engram.swarm-demo/execution-profile.v7", digest) for digest in CARRIER_PROFILES),
        }
        and binding.HasField("inspection")
        and binding.HasField("stage")
        and binding.stage.completes_task
        and not any(
            binding.HasField(name)
            for name in ("service", "lift", "manipulation", "cooperative", "target_pose")
        ),
        "INSPECTION_PROFILE_REQUIRED",
    )
    parents = installed_full_routes(
        CARRIER_BASE_PROFILE_SHA256
        if config.source_profile_sha256.hex() in CARRIER_PROFILES - FULL_PROFILES
        else config.source_profile_sha256.hex()
    )["parents"]
    target = next(
        (
            p
            for p in parents
            if p["task_name"] == binding.task_name == q.assembly_name and not p.get("part_name")
        ),
        None,
    )
    require(
        target is not None
        and robots[binding.robot_id].robot_name == q.robot_name == "I1"
        and q.assembly_name == binding.request.inspect.assembly_name
        and q.sensor_name == "I1.construction.inspection"
        and q.sensor_profile_sha256 == config.source_profile_sha256
        and q.goal_sha256.hex()
        == "af5f4b8acfd057ae400a10f231681ad2ec8ba89dac8a7854d49096b83bcabb55"
        and q.design_sha256.hex()
        == "f1a8edda6aca373e8a0587aab85b6e36572a456f91a5d7bf872b5504b9d3d764",
        "INSPECTION_QUALIFICATION_BINDING",
    )
    expected = {
        p["part_name"]: p
        for p in parents
        if p.get("part_name", "").startswith(q.assembly_name + ".")
    }
    require(
        [p.part_name for p in q.parts] == sorted(expected)
        and list(q.requirement_names) == sorted(target["requirement_names"])
        and list(q.mate_names)
        == sorted(m.mate_name for m in construction.mates if m.assembly_name == q.assembly_name),
        "INSPECTION_TARGET_SET",
    )
    for part in q.parts:
        original = next(p.part for p in construction.parts if p.part.part_name == part.part_name)
        raw = expected[part.part_name]["target_pose"]
        pose = part.target_pose
        require(
            [pose.x_m, pose.y_m, pose.z_m] == raw["xyz_m"]
            and [pose.qx, pose.qy, pose.qz, pose.qw] == raw["quaternion_xyzw"],
            "INSPECTION_TARGET_POSE",
        )
        require(
            math.isfinite(part.minimum_floor_support_force_n)
            and (
                part.minimum_floor_support_force_n >= original.mass_kg * 9.81 / 2
                if part.part_name.endswith(".base")
                else part.minimum_floor_support_force_n == 0
            ),
            "INSPECTION_FLOOR_SUPPORT",
        )
    require(
        1000 <= q.stable_duration_ticks <= 5000
        and q.stable_duration_ticks < binding.max_duration_ticks
        and all(
            math.isfinite(value) and 0 < value <= upper
            for value, upper in (
                (q.position_tolerance_m, 0.02),
                (q.orientation_tolerance_rad, math.pi / 60),
                (q.stopped_velocity_m_s, 0.02),
                (q.stopped_angular_velocity_rad_s, 0.02),
                (q.maximum_view_range_m, 3.0),
            )
        ),
        "INSPECTION_BOUNDS",
    )
    return (
        {f"asset.{name}" for name in expected}
        | {f"mate.{name}" for name in q.mate_names}
        | {"sensor.I1.construction.inspection"}
    )


def status(owner, record, *, cancel):
    q = owner.skills[record.command.binding_sha256].binding.inspection
    phase = "STARTED"
    if cancel or record.report.phase == wire.ADAPTER_PHASE_STOPPED:
        phase = "STOPPED"
    elif owner.world.tick - record.native_accepted_tick >= q.stable_duration_ticks:
        phase = "COMPLETED"
    return CommandStatus(
        str(record.command.execution_id.hex()),
        "I1",
        phase,
        "",
        record.native_accepted_tick,
        owner.world.tick,
    )


def observation(owner, robot_id, common):
    records = [
        r
        for r in owner.grants.values()
        if r.submitted
        and r.command.robot_id == robot_id
        and r.command.request.WhichOneof("operation") == "inspect"
    ]
    if not records:
        return None
    record = records[-1]
    q = owner.skills[record.command.binding_sha256].binding.inspection
    fields = {
        **common,
        "schema_version": "engram.swarm-demo/observation.v7",
        "execution_id": record.command.execution_id,
        "source_profile_sha256": q.sensor_profile_sha256,
    }
    try:
        values = owner.world.construction_inspection_reading(q.assembly_name)
    except PhysicsError:
        return wire.RobotObservation(
            **{**fields, "available": False},
            observation_id=uuid7().bytes,
            sensor_name=q.sensor_name,
        )
    return wire.RobotObservation(
        **fields,
        observation_id=uuid7().bytes,
        sensor_name=q.sensor_name,
        construction_inspection=wire.ConstructionInspectionReadings(**values),
    )
