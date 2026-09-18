"""Explicit v3 single-arm qualification and public native observation encoding."""

from dataclasses import asdict
import math

from engram.demo.v1 import swarm_pb2 as wire
from .gateway_wire import uuid7

PROFILE = "engram.swarm-demo/execution-profile.v3"
MIXED_PROFILE = "engram.swarm-demo/execution-profile.v4"
COMMAND = "engram.swarm-demo/command.v3"
OBSERVATION = "engram.swarm-demo/observation.v3"


def qualify(config, construction, mechanisms, binding, robot_name, require):
    q = binding.manipulation
    require(not q.additional_mate_names, "MULTI_MATE_VERSION_REQUIRED")
    kind = binding.request.WhichOneof("operation")
    request = getattr(binding.request, kind)
    require(
        config.execution_profile_version
        in {PROFILE, MIXED_PROFILE, "engram.swarm-demo/execution-profile.v5"}
        and binding.HasField("manipulation"),
        "MANIPULATION_VERSION_REQUIRED",
    )
    require(
        not binding.HasField("lift") and not binding.HasField("target_pose"),
        "MANIPULATION_POSE_FORBIDDEN",
    )
    destination = request.destination_name if kind == "place" else ""
    qualify_reading(
        config,
        construction,
        mechanisms,
        q,
        robot_name,
        request.part_name,
        request.grasp_name,
        destination,
        require,
    )


def qualify_reading(
    config,
    construction,
    mechanisms,
    q,
    robot_name,
    part_name,
    grasp_name,
    destination,
    require,
    *,
    collective=False,
    carrier_target=None,
):
    require(
        0 < q.max_wall_duration_ns <= 180_000_000_000
        if config.execution_profile_version
        in {"engram.swarm-demo/execution-profile.v6", "engram.swarm-demo/execution-profile.v7"}
        else q.max_wall_duration_ns == 0,
        "MANIPULATION_WALL_BOUND",
    )
    require(
        not q.additional_mate_names
        or config.execution_profile_version
        in {
            "engram.swarm-demo/execution-profile.v5",
            "engram.swarm-demo/execution-profile.v6",
            "engram.swarm-demo/execution-profile.v7",
        },
        "MULTI_MATE_VERSION_REQUIRED",
    )
    require(
        list(q.additional_mate_names) == sorted(set(q.additional_mate_names))
        and len(q.additional_mate_names) <= 3
        and destination not in q.additional_mate_names
        and (destination or not q.additional_mate_names),
        "MULTI_MATE_NAMES",
    )
    require(construction is not None and mechanisms is not None, "MANIPULATION_NATIVE_BINDING")
    parts = {part.part.part_name: part.part for part in construction.parts}
    robots = {robot["name"]: robot for robot in mechanisms.configuration["robots"]}
    require(q.robot_name == robot_name and robot_name in {"A1", "L1", "S1"}, "SINGLE_ARM_REQUIRED")
    part = parts.get(part_name)
    require(
        part is not None
        and part.minimum_manipulators == (2 if collective else 1)
        and part.mass_kg <= robots[robot_name]["payload_kg"] * (2 if collective else 1),
        "SINGLE_ARM_PAYLOAD",
    )
    require(
        q.part_name == part_name
        and q.grasp_name == grasp_name
        and q.grasp_index < len(part.grasp_frames)
        and q.grasp_name == f"{part.part_name}.grasp.{q.grasp_index}"
        and q.part_mass_kg == part.mass_kg
        and q.sensor_name == f"{robot_name}.arm.manipulation"
        and q.sensor_profile_sha256 == config.mechanisms_profile_sha256,
        "MANIPULATION_QUALIFICATION_BINDING",
    )
    require(q.destination_name == destination, "MANIPULATION_DESTINATION_BINDING")
    if q.support_target_name:
        from .composition import (
            construction_service_components,
            FULL_PROFILE_SHA256,
            CARRIER_PROFILES,
            FULL_V12_PROFILE_SHA256,
            FULL_V13_PROFILE_SHA256,
            FULL_V15_PROFILE_SHA256,
            FULL_V16_PROFILE_SHA256,
            FULL_V17_PROFILE_SHA256,
            FULL_V19_PROFILE_SHA256,
            FULL_V20_PROFILE_SHA256,
            NAVIGATION_PROFILE_SHA256,
        )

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
                *(
                    ("engram.swarm-demo/execution-profile.v7", digest)
                    for digest in CARRIER_PROFILES
                ),
            }
            and q.support_target_name == destination == part_name + ".floor-goal"
            and part_name.endswith(".base")
            and not q.additional_mate_names,
            "FLOOR_SUPPORT_PROFILE_REQUIRED",
        )
        targets = construction_service_components(config.source_profile_sha256)["support_targets"]
        target = next((t for t in targets if t.name == q.support_target_name), None)
        require(target is not None, "FLOOR_SUPPORT_TARGET_REQUIRED")
        p = q.support_target_pose
        require(
            q.HasField("support_target_pose")
            and (p.x_m, p.y_m, p.z_m) == target.pose.xyz_m
            and (p.qx, p.qy, p.qz, p.qw) == target.pose.quaternion_xyzw
            and q.min_support_force_n >= part.mass_kg * 9.81 / 2,
            "FLOOR_SUPPORT_TARGET_BINDING",
        )
    elif destination and carrier_target is not None:
        require(
            destination == carrier_target.name and part_name == carrier_target.part_name,
            "CARRIER_DESTINATION_BINDING",
        )
    elif destination:
        require(
            any(
                m.mate_name == destination and m.installed_part_name == part.part_name
                for m in construction.mates
            ),
            "APPROVED_MATE_REQUIRED",
        )
        for additional in q.additional_mate_names:
            require(
                any(
                    m.mate_name == additional and m.installed_part_name == part.part_name
                    for m in construction.mates
                ),
                "APPROVED_MATE_REQUIRED",
            )
    require(
        bool(q.support_target_name) == q.HasField("support_target_pose"), "FLOOR_SUPPORT_POSE_SCOPE"
    )
    require(
        all(
            math.isfinite(v) and 0 < v <= cap
            for v, cap in (
                (q.position_tolerance_m, 0.02),
                (q.orientation_tolerance_rad, math.pi / 60),
                (q.stopped_velocity_m_s, 0.02),
                (q.stopped_angular_velocity_rad_s, 0.02),
                (q.max_tool_force_n, 600),
            )
        ),
        "MANIPULATION_BOUNDS",
    )
    require(
        math.isfinite(q.min_support_force_n)
        and 0.05 <= q.min_support_force_n <= part.mass_kg * 9.81
        and 1000 <= q.stable_duration_ticks <= 5000,
        "MANIPULATION_SUPPORT_BOUNDS",
    )


def observation(owner, robot_id, common):
    from .gateway_construction import qualification, MANIPULATION

    bindings = [
        r.binding for r in owner.config.skills if qualification(r.binding, robot_id) is not None
    ]
    if not bindings:
        return None
    records = [
        r
        for r in owner.grants.values()
        if r.submitted
        and qualification(owner.skills[r.command.binding_sha256].binding, robot_id) is not None
        and r.command.request.WhichOneof("operation") in MANIPULATION
    ]
    execution = b""
    binding = bindings[0]
    if records:
        execution = records[-1].command.execution_id
        binding = owner.skills[records[-1].command.binding_sha256].binding
    q = qualification(binding, robot_id)
    if binding.HasField("cooperative"):
        pair = (binding.cooperative.primary, binding.cooperative.partner)
        samples = owner.world.cooperative_manipulation_observation(
            tuple(p.robot_name for p in pair),
            q.part_name,
            tuple(p.grasp_name for p in pair),
            q.destination_name,
        )
        sample = samples[0 if robot_id == binding.robot_id else 1]
    else:
        sample = owner.world.manipulation_observation(
            q.robot_name, q.part_name, q.grasp_name, q.destination_name
        )
    values = asdict(sample)
    values.pop("physical_effect_verified")
    if q.additional_mate_names:
        values["additional_mates"] = [
            wire.AssemblyMateReadings(**owner.world.assembly_mate_readings(name))
            for name in q.additional_mate_names
        ]
    for name in ("tool_pose", "part_pose"):
        pose = getattr(sample, name)
        x, y, z = pose.xyz_m
        qx, qy, qz, qw = pose.quaternion_xyzw
        values[name] = wire.Pose(x_m=x, y_m=y, z_m=z, qx=qx, qy=qy, qz=qz, qw=qw)
    fields = {
        **common,
        "schema_version": "engram.swarm-demo/observation.v5"
        if q.support_target_name
        else "engram.swarm-demo/observation.v4"
        if q.additional_mate_names
        else OBSERVATION,
        "execution_id": execution,
        "source_profile_sha256": q.sensor_profile_sha256,
    }
    return wire.RobotObservation(
        **fields,
        observation_id=uuid7().bytes,
        sensor_name=q.sensor_name,
        manipulation=wire.ManipulationReadings(**values),
    )
