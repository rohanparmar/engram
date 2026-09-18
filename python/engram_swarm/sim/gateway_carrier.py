"""Explicit joint arm/fork qualification; raw contact evidence never grants custody."""

import math
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from .gateway_wire import uuid7

PROFILE = "engram.swarm-demo/execution-profile.v7"
COMMAND = "engram.swarm-demo/command.v7"
OBSERVATION = "engram.swarm-demo/observation.v8"
OPERATIONS = {"place", "loaded_transport", "pickup"}


def qualify(config, construction, binding, robots, require):
    from .composition import CARRIER_PROFILE_SHA256, construction_service_components

    q = binding.carrier
    require(
        config.execution_profile_version == PROFILE
        and config.source_profile_sha256.hex() == CARRIER_PROFILE_SHA256,
        "CARRIER_PROFILE_REQUIRED",
    )
    kind = binding.request.WhichOneof("operation")
    require(
        kind in OPERATIONS
        and binding.HasField("manipulation")
        and binding.HasField("stage")
        and not binding.stage.completes_task
        and not any(binding.HasField(f) for f in ("cooperative", "service", "inspection", "lift")),
        "CARRIER_OPERATION_REQUIRED",
    )
    require(
        binding.robot_id in robots
        and robots[binding.robot_id].robot_name == "A1"
        and q.carrier_robot_id in robots
        and robots[q.carrier_robot_id].robot_name == q.carrier_name == "C2"
        and q.carrier_robot_id != binding.robot_id,
        "CARRIER_PARTICIPANT_BINDING",
    )
    require(
        bool(q.carrier_manifest_version)
        and q.carrier_manifest_activation_generation > 0
        and len(q.carrier_manifest_sha256) == 32,
        "CARRIER_MANIFEST_BINDING",
    )
    components = construction_service_components(config.source_profile_sha256)
    target = components["carrier_supports"][0]
    request = getattr(binding.request, kind)
    part = next((p.part for p in construction.parts if p.part.part_name == request.part_name), None)
    p = q.support_pose_relative
    require(
        part is not None
        and part.minimum_manipulators == 1
        and part.mass_kg <= 30
        and q.part_mass_kg == part.mass_kg
        and target.part_name == request.part_name
        and target.name == q.support_target_name
        and target.carrier_name == q.carrier_name
        and q.HasField("support_pose_relative")
        and (p.x_m, p.y_m, p.z_m) == target.pose.xyz_m
        and (p.qx, p.qy, p.qz, p.qw) == target.pose.quaternion_xyzw
        and q.fork_sensor_name == "C2.carrier"
        and q.fork_binding_sha256 == config.mechanisms_profile_sha256,
        "CARRIER_SUPPORT_BINDING",
    )
    require(
        not binding.manipulation.support_target_name
        and not binding.manipulation.HasField("support_target_pose")
        and not binding.manipulation.additional_mate_names,
        "CARRIER_SUPPORT_AMBIGUOUS",
    )
    require(
        all(
            math.isfinite(v) and 0 < v <= cap
            for v, cap in (
                (q.max_position_error_m, 0.02),
                (q.max_angle_error_rad, 0.04),
                (q.max_relative_speed_m_s, 0.02),
                (q.max_relative_angular_speed_rad_s, 0.02),
            )
        )
        and 1000 <= q.stable_duration_ticks <= 5000
        and q.stable_duration_ticks < binding.max_duration_ticks,
        "CARRIER_SUPPORT_BOUNDS",
    )
    if kind == "place":
        require(request.destination_name == target.name, "CARRIER_DESTINATION_BINDING")
    if kind == "loaded_transport":
        require(
            not request.partner_robot_id and not request.partner_grasp_name,
            "CARRIER_NO_COOPERATIVE_GRASP",
        )
        zone = next(
            (z for z in components["profile"].zones if z.name == request.destination_zone), None
        )
        p = binding.target_pose
        require(
            zone is not None
            and binding.HasField("target_pose")
            and (p.x_m, p.y_m, p.z_m, p.qx, p.qy, p.qz, p.qw)
            == (
                zone.x_m,
                zone.y_m,
                0,
                0,
                0,
                math.sin(zone.yaw_rad / 2),
                math.cos(zone.yaw_rad / 2),
            ),
            "CARRIER_TARGET_BINDING",
        )
    return target, {
        "support." + target.name,
        "mechanism.C2.lift",
        "robot." + str(UUID(bytes=q.carrier_robot_id)),
    }


def observation(owner, robot_id, common):
    if owner.config.execution_profile_version != PROFILE:
        return None
    bindings = [
        r.binding
        for r in owner.config.skills
        if r.binding.HasField("carrier") and r.binding.carrier.carrier_robot_id == robot_id
    ]
    if not bindings:
        return None
    records = [
        r
        for r in owner.grants.values()
        if r.submitted
        and owner.skills[r.command.binding_sha256].binding.HasField("carrier")
        and owner.skills[r.command.binding_sha256].binding.carrier.carrier_robot_id == robot_id
    ]
    binding = owner.skills[records[-1].command.binding_sha256].binding if records else bindings[0]
    q = binding.carrier
    measured = owner.world.carrier_observation(q.carrier_name)
    values = {
        name: measured[name]
        for name in (
            "part_name",
            "support_target_name",
            "fork_contact_force_n",
            "lift_load_n",
            "relative_speed_m_s",
            "relative_angular_speed_rad_s",
            "carrier_speed_m_s",
            "carrier_yaw_rate_rad_s",
        )
    }
    for name in ("part_pose", "support_pose"):
        p = measured[name]
        x, y, z = p.xyz_m
        qx, qy, qz, qw = p.quaternion_xyzw
        values[name] = wire.Pose(x_m=x, y_m=y, z_m=z, qx=qx, qy=qy, qz=qz, qw=qw)
    fields = {
        **common,
        "schema_version": OBSERVATION,
        "execution_id": records[-1].command.execution_id if records else b"",
        "source_profile_sha256": q.fork_binding_sha256,
    }
    return wire.RobotObservation(
        **fields,
        observation_id=uuid7().bytes,
        sensor_name=q.fork_sensor_name,
        carrier=wire.CarrierReadings(**values),
    )
