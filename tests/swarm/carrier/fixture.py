"""Native operator fixture bindings; canonical manifests/Procedures are supplied separately."""

import hashlib
import math
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.sim import World
from engram_swarm.sim.composition import CARRIER_PROFILE_SHA256, construction_service_components
from engram_swarm.sim.gateway_wire import canonical


def configuration(host, *, profile_sha256=CARRIER_PROFILE_SHA256):
    components = construction_service_components(bytes.fromhex(profile_sha256))
    world = World("carrier-binding-material", **components)
    config = host.configuration()
    template = wire.SimulationSkillBinding()
    template.CopyFrom(config.skills[0].binding)
    config.ClearField("skills")
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v7"
    config.source_profile_sha256 = bytes.fromhex(world.profile.sha256)
    config.static_scene_mjcf = components["static_scene_mjcf"].encode()
    config.static_scene_sha256 = bytes.fromhex(components["static_scene_sha256"])
    config.scene_sha256 = config.static_scene_sha256
    config.model_sha256 = bytes.fromhex(world.model_sha256)
    config.mechanisms_profile_sha256 = bytes.fromhex(components["mechanisms"].sha256)
    config.max_lease_duration_ns = 600_000_000_000
    target = components["carrier_supports"][0]
    part = next(
        p.part for p in components["construction"].parts if p.part.part_name == target.part_name
    )
    previous = []
    for stage, kind, carried in (
        ("pickup", "pickup", False),
        ("fork-place", "place", True),
        ("fork-carry", "loaded_transport", True),
        ("fork-retrieve", "pickup", True),
        ("install-floor", "place", False),
    ):
        b = wire.SimulationSkillBinding()
        b.CopyFrom(template)
        b.task_name, b.robot_id = part.part_name, host.robots["A1"]
        b.ClearField("target_pose")
        b.max_duration_ticks, b.max_speed_m_s = 30000, 0.03
        b.request.Clear()
        request = getattr(b.request, kind)
        request.part_name, request.grasp_name = part.part_name, part.part_name + ".grasp.0"
        if kind == "place":
            request.destination_name = target.name
        if kind == "loaded_transport":
            request.destination_zone, request.reverse = "carrier-delivery", True
            b.target_pose.CopyFrom(wire.Pose(x_m=-7.5, y_m=9.8, qz=1, qw=math.cos(math.pi / 2)))
        b.manipulation.CopyFrom(
            wire.SimulationManipulationQualification(
                robot_name="A1",
                part_name=part.part_name,
                grasp_name=request.grasp_name,
                destination_name=target.name if kind == "place" else "",
                sensor_name="A1.arm.manipulation",
                sensor_profile_sha256=config.mechanisms_profile_sha256,
                part_mass_kg=part.mass_kg,
                position_tolerance_m=0.02,
                orientation_tolerance_rad=math.pi / 60,
                stopped_velocity_m_s=0.02,
                stopped_angular_velocity_rad_s=0.02,
                max_tool_force_n=200,
                min_support_force_n=0.05,
                stable_duration_ticks=1000,
                max_wall_duration_ns=180_000_000_000,
            )
        )
        b.stage.CopyFrom(
            wire.SimulationTaskStage(
                stage_name=stage,
                required_predecessors=previous,
                expected_predicate={
                    "pickup": "simulation.part-held-stopped",
                    "place": "simulation.part-supported-released",
                    "loaded_transport": "simulation.part-carried-stopped",
                }[kind],
                completes_task=False,
            )
        )
        previous = [stage]
        resources = {
            "task." + part.part_name,
            "asset." + part.part_name,
            "mechanism.A1.arm",
            "robot." + str(UUID(bytes=b.robot_id)),
        }
        if carried:
            x, y, z = target.pose.xyz_m
            qx, qy, qz, qw = target.pose.quaternion_xyzw
            b.carrier.CopyFrom(
                wire.SimulationCarrierQualification(
                    carrier_robot_id=host.robots["C2"],
                    carrier_name="C2",
                    carrier_manifest_version=b.manifest_version,
                    carrier_manifest_activation_generation=1,
                    carrier_manifest_sha256=b.manifest_sha256,
                    support_target_name=target.name,
                    support_pose_relative=wire.Pose(
                        x_m=x, y_m=y, z_m=z, qx=qx, qy=qy, qz=qz, qw=qw
                    ),
                    fork_sensor_name="C2.carrier",
                    fork_binding_sha256=config.mechanisms_profile_sha256,
                    part_mass_kg=part.mass_kg,
                    max_position_error_m=0.02,
                    max_angle_error_rad=0.04,
                    max_relative_speed_m_s=0.02,
                    max_relative_angular_speed_rad_s=0.02,
                    stable_duration_ticks=1000,
                )
            )
            resources.update(
                {
                    "mechanism.C2.lift",
                    "support." + target.name,
                    "robot." + str(UUID(bytes=host.robots["C2"])),
                }
            )
        if stage == "install-floor":
            floor = next(t for t in components["support_targets"] if t.part_name == part.part_name)
            b.request.place.destination_name = floor.name
            b.manipulation.destination_name = floor.name
            b.manipulation.support_target_name = floor.name
            x, y, z = floor.pose.xyz_m
            qx, qy, qz, qw = floor.pose.quaternion_xyzw
            b.manipulation.support_target_pose.CopyFrom(
                wire.Pose(x_m=x, y_m=y, z_m=z, qx=qx, qy=qy, qz=qz, qw=qw)
            )
            b.manipulation.min_support_force_n = part.mass_kg * 9.81 / 2
            b.stage.completes_task = True
            resources.add("support." + floor.name)
        if kind == "loaded_transport":
            resources.add("zone.carrier-delivery")
        b.ClearField("binding_sha256")
        b.procedure_sha256 = hashlib.sha256(canonical(b.procedure)).digest()
        b.binding_sha256 = hashlib.sha256(canonical(b)).digest()
        config.skills.add(binding=b, resources=sorted(resources))
    return config
