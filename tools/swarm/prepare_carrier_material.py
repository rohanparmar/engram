"""Offline full-goal carrier commissioning material; no authority or effects.

Only solar-04.base's stage chain is replaced. The original 34 parents and 96
requirements remain, with one additional independent C2 approach task. The
commissioned starts do not qualify the original-start construction campaign.
"""

import base64
import hashlib
import json
import math
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import common_pb2 as common, robot_manifest_pb2 as manifest_wire
from engram_swarm.sim import World
from engram_swarm.sim.composition import (
    CARRIER_BALANCED_PROFILE_SHA256,
    CARRIER_BASE_PROFILE_SHA256,
    construction_service_components,
)
from tools.swarm import prepare_construction as full

PARENT = "solar-04.base"
APPROACH_TASK = "approach-C2-carrier"
A1_STAGES = (
    "pickup",
    "arm-back",
    "arm-handoff",
    "fork-place",
    "fork-carry",
    "arm-follow",
    "fork-retrieve",
    "install-floor",
)
SCENE_DIRECTORY = full.ROOT / "demo/swarm/assets/construction-carrier-worksite-v3"


def prepare_material(identity):
    material = full.prepare_material(identity, profile_sha256=CARRIER_BASE_PROFILE_SHA256)
    components = construction_service_components(bytes.fromhex(CARRIER_BALANCED_PROFILE_SHA256))
    world = World("offline-carrier-full-material", **components)
    robots = {r["name"]: r for r in identity["robots"]}
    ids = {name: UUID(r["robot_id"]).bytes for name, r in robots.items()}
    skills = [
        wire.SimulationSkillBinding.FromString(base64.b64decode(s)) for s in material["skills"]
    ]
    procedures = {b.request.WhichOneof("operation"): b.procedure for b in skills}
    old_parent = [b for b in skills if b.task_name == PARENT]
    templates = {b.request.WhichOneof("operation"): b for b in old_parent}
    skills = [b for b in skills if b.task_name != PARENT]
    support = components["carrier_supports"][0]
    mechanism_digest = components["mechanisms"].sha256
    zones = {z.name: z for z in world.profile.zones}
    resources = set()
    previous = []
    for stage, operation, zone, reverse, ticks, speed in (
        ("pickup", "pickup", None, False, 15000, 0.03),
        ("arm-back", "loaded_transport", "arm-back", True, 30000, 0.05),
        ("arm-handoff", "loaded_transport", "arm-handoff", False, 30000, 0.12),
        ("fork-place", "place", None, False, 15000, 0.03),
        ("fork-carry", "loaded_transport", "carrier-delivery", True, 20000, 0.03),
        ("arm-follow", "navigate", "arm-retrieve", False, 5000, 0.12),
        ("fork-retrieve", "pickup", None, False, 15000, 0.03),
        ("install-floor", "place", None, False, 30000, 0.03),
    ):
        b = wire.SimulationSkillBinding()
        b.CopyFrom(templates[operation])
        b.ClearField("target_pose")
        b.max_duration_ticks, b.max_speed_m_s = ticks, speed
        b.request.Clear()
        request = getattr(b.request, operation)
        if operation != "navigate":
            request.part_name, request.grasp_name = PARENT, PARENT + ".grasp.0"
            resources.update({"asset." + PARENT, "mechanism.A1.arm"})
        if operation == "place":
            request.destination_name = (
                support.name
                if stage == "fork-place"
                else templates["place"].request.place.destination_name
            )
            b.manipulation.destination_name = request.destination_name
            resources.add("support." + request.destination_name)
            if stage == "fork-place":
                b.manipulation.ClearField("support_target_name")
                b.manipulation.ClearField("support_target_pose")
                b.manipulation.min_support_force_n = 0.05
        if zone:
            request.destination_zone = zone
            if operation == "loaded_transport":
                request.reverse = reverse
            z = zones[zone]
            b.target_pose.CopyFrom(
                wire.Pose(
                    x_m=z.x_m, y_m=z.y_m, qz=math.sin(z.yaw_rad / 2), qw=math.cos(z.yaw_rad / 2)
                )
            )
            resources.add("zone." + zone)
        b.stage.CopyFrom(
            wire.SimulationTaskStage(
                stage_name=stage,
                required_predecessors=previous,
                expected_predicate={
                    "pickup": "simulation.part-held-stopped",
                    "place": "simulation.part-supported-released",
                    "loaded_transport": "simulation.part-carried-stopped",
                    "navigate": "simulation.at-zone-stopped",
                }[operation],
                completes_task=stage == "install-floor",
            )
        )
        if stage in {"fork-place", "fork-carry", "fork-retrieve"}:
            b.carrier.CopyFrom(
                wire.SimulationCarrierQualification(
                    carrier_robot_id=ids["C2"],
                    carrier_name="C2",
                    support_target_name=support.name,
                    support_pose_relative=full._pose(
                        {
                            "xyz_m": support.pose.xyz_m,
                            "quaternion_xyzw": support.pose.quaternion_xyzw,
                        }
                    ),
                    fork_sensor_name="C2.carrier",
                    fork_binding_sha256=bytes.fromhex(mechanism_digest),
                    part_mass_kg=b.manipulation.part_mass_kg,
                    max_position_error_m=0.02,
                    max_angle_error_rad=0.04,
                    max_relative_speed_m_s=0.02,
                    max_relative_angular_speed_rad_s=0.02,
                    stable_duration_ticks=1000,
                )
            )
            resources.update({"mechanism.C2.lift", "support." + support.name})
        previous = [stage]
        skills.append(b)
    approach = wire.SimulationSkillBinding(
        task_name=APPROACH_TASK,
        robot_id=ids["C2"],
        procedure=procedures["navigate"],
        max_duration_ticks=5000,
        max_speed_m_s=0.15,
    )
    approach.request.navigate.destination_zone = "carrier-load"
    z = zones["carrier-load"]
    approach.target_pose.CopyFrom(
        wire.Pose(x_m=z.x_m, y_m=z.y_m, qz=math.sin(z.yaw_rad / 2), qw=math.cos(z.yaw_rad / 2))
    )
    skills.append(approach)
    material["tasks"] = [t for t in material["tasks"] if t["task_name"] != PARENT] + [
        dict(task_name=PARENT, resources=sorted(resources)),
        dict(task_name=APPROACH_TASK, resources=["zone.carrier-load"]),
    ]
    manifests = {}
    for name, robot in robots.items():
        operations = {
            s.skill_name
            for s in manifest_wire.RobotManifest.FromString(
                base64.b64decode(
                    next(m for m in material["manifests"] if m["robot_name"] == name)["manifest"]
                )
            ).skills
        }
        if name == "C2":
            operations.update({"navigate", "loaded_transport"})
        m, artifact, declaration = full._manifest(
            identity,
            robot,
            sorted(operations),
            procedures,
            world.profile,
            world.model_sha256,
            mechanism_digest,
        )
        if name == "C2":
            m.sensor_capabilities.add(
                capability_id="C2.carrier",
                modality="carrier",
                coordinate_frames=["C2.lift", "world"],
                limits=full._struct(
                    {"sensor_profile_sha256": mechanism_digest, "valid_for_ticks": 50}
                ),
                maximum_privacy_class=common.PRIVACY_CLASS_SITE_INTERNAL,
                status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
            )
            artifact.content_hash = hashlib.sha256(full._raw(m)).digest()
        manifests[name] = m
        next(entry for entry in material["manifests"] if entry["robot_name"] == name).update(
            manifest=full._b64(m),
            artifact=full._b64(artifact),
            declaration_preimage=full._b64(declaration),
        )
    for b in skills:
        if b.HasField("inspection"):
            b.inspection.sensor_profile_sha256 = bytes.fromhex(world.profile.sha256)
    config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v7"
    config.source_profile_sha256 = bytes.fromhex(world.profile.sha256)
    config.model_sha256 = bytes.fromhex(world.model_sha256)
    # Bind the exact canonical bytes retained by import_assets, including newline.
    scene = json.loads((SCENE_DIRECTORY / "scene-package.json").read_bytes())
    config.scene_sha256 = hashlib.sha256(full._json(scene) + b"\n").digest()
    config.static_scene_sha256 = bytes.fromhex(components["static_scene_sha256"])
    config.static_scene_mjcf = components["static_scene_mjcf"].encode()
    material["native_initialize"] = full._b64(config)
    material["skills"] = [full._b64(b) for b in skills]
    catalogue = wire.ConstructionPlanCatalogue.FromString(base64.b64decode(material["catalogue"]))
    nominal = wire.ConstructionPlanNominalInputs.FromString(base64.b64decode(material["nominal"]))
    catalogue.ancillary_task_names.append(APPROACH_TASK)
    catalogue.ancillary_task_names.sort()
    catalogue.ancillary_tasks.add(task_name=APPROACH_TASK)
    nominal.workers.add(worker_name="C2", robot_id=ids["C2"])
    for worker in nominal.workers:
        worker.manifest_sha256 = hashlib.sha256(full._raw(manifests[worker.worker_name])).digest()
    nominal.task_qualifications.add(task_name=APPROACH_TASK).allowed_combinations.add(
        worker_names=["C2"]
    )
    nominal.workers.sort(key=lambda w: w.worker_name)
    nominal.task_qualifications.sort(key=lambda q: q.task_name)
    for key, message, field in (
        ("catalogue", catalogue, "catalogue_sha256"),
        ("nominal", nominal, "inputs_sha256"),
    ):
        message.ClearField(field)
        setattr(message, field, hashlib.sha256(full._raw(message)).digest())
        material[key] = full._b64(message)
    verification = wire.SimulationVerificationProfile.FromString(
        base64.b64decode(material["verification"])
    )
    verification.verifier_profile_sha256 = hashlib.sha256(
        full._json(
            {
                "profile": world.profile.sha256,
                "rules": "native carrier-v3; original final bounds and dwell",
            }
        )
    ).digest()
    material["verification"] = full._b64(verification)
    return material
