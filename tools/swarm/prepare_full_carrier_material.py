"""Offline full original-start carrier material; canonical authority remains unbound."""

import base64
import hashlib
import math
from uuid import UUID

from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import common_pb2 as common, robot_manifest_pb2 as manifest_wire
from engram_swarm.sim import World
from engram_swarm.sim.composition import construction_service_components, installed_full_routes
from tools.swarm import prepare_construction as full, prepare_carrier_material as carrier
from tools.swarm.prepare_full_carrier import (
    APPROACH_TASK,
    PARENT,
    PROFILE_SHA256,
    V2_PROFILE_SHA256,
    V3_PROFILE_SHA256,
    V4_PROFILE_SHA256,
)


def _decode(material, name, kind):
    return kind.FromString(base64.b64decode(material[name]))


def _carrier_manifest(identity, world, procedures, mechanism_digest):
    robot = next(r for r in identity["robots"] if r["name"] == "C2")
    manifest, artifact, declaration = full._manifest(
        identity,
        robot,
        ["loaded_transport", "navigate"],
        procedures,
        world.profile,
        world.model_sha256,
        mechanism_digest,
    )
    manifest.sensor_capabilities.add(
        capability_id="C2.carrier",
        modality="carrier",
        coordinate_frames=["C2.lift", "world"],
        limits=full._struct({"sensor_profile_sha256": mechanism_digest, "valid_for_ticks": 50}),
        maximum_privacy_class=common.PRIVACY_CLASS_SITE_INTERNAL,
        status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
    )
    artifact.content_hash = hashlib.sha256(full._raw(manifest)).digest()
    return manifest, artifact, declaration


def _approach(skills, routes, identity, procedure):
    robot = next(r for r in identity["robots"] if r["name"] == "C2")
    tasks = []
    for index, stage in enumerate(routes["carrier_approach"]):
        x, y, yaw = stage["target_xy_yaw"]
        b = wire.SimulationSkillBinding(
            task_name=f"{APPROACH_TASK}-{index:02d}",
            robot_id=UUID(robot["robot_id"]).bytes,
            procedure=procedure,
            max_duration_ticks=stage["max_duration_ticks"],
            max_speed_m_s=stage["max_speed_m_s"],
            target_pose=wire.Pose(x_m=x, y_m=y, qz=math.sin(yaw / 2), qw=math.cos(yaw / 2)),
        )
        b.request.navigate.destination_zone = stage["zone_name"]
        skills.append(b)
        tasks.append(dict(task_name=b.task_name, resources=["zone." + stage["zone_name"]]))
    return tasks


def prepare_material(identity, *, profile_sha256=PROFILE_SHA256):
    if profile_sha256 not in {
        PROFILE_SHA256,
        V2_PROFILE_SHA256,
        V3_PROFILE_SHA256,
        V4_PROFILE_SHA256,
    }:
        raise ValueError("explicit full-carrier profile required")
    material = full.prepare_material(identity, profile_sha256=profile_sha256)
    components = construction_service_components(bytes.fromhex(profile_sha256))
    world = World("offline-original-carrier-material", **components)
    skills = [
        wire.SimulationSkillBinding.FromString(base64.b64decode(s)) for s in material["skills"]
    ]
    # Reuse the already qualified carrier binding semantics and original IDs;
    # the owner derives all manifests/fences anew from this material.
    commissioned = carrier.prepare_material(identity)
    inserted = {
        b.stage.stage_name: b
        for b in (
            wire.SimulationSkillBinding.FromString(base64.b64decode(s))
            for s in commissioned["skills"]
        )
        if b.task_name == PARENT
        and b.stage.stage_name in {"fork-place", "fork-carry", "arm-follow", "fork-retrieve"}
    }
    for b in skills:
        if b.task_name == PARENT and b.stage.stage_name in inserted:
            stage = wire.SimulationTaskStage()
            stage.CopyFrom(b.stage)
            b.CopyFrom(inserted[stage.stage_name])
            b.stage.CopyFrom(stage)
    parent = next(t for t in material["tasks"] if t["task_name"] == PARENT)
    parent["resources"] = sorted(
        set(parent["resources"]) | {"mechanism.C2.lift", "support.C2-base-support"}
    )
    procedures = {b.request.WhichOneof("operation"): b.procedure for b in skills}
    manifest, artifact, declaration = _carrier_manifest(
        identity, world, procedures, components["mechanisms"].sha256
    )
    next(m for m in material["manifests"] if m["robot_name"] == "C2").update(
        manifest=full._b64(manifest),
        artifact=full._b64(artifact),
        declaration_preimage=full._b64(declaration),
    )
    routes = installed_full_routes(profile_sha256)
    approach = _approach(skills, routes, identity, procedures["navigate"])
    material["tasks"].extend(approach)
    catalogue = _decode(material, "catalogue", wire.ConstructionPlanCatalogue)
    nominal = _decode(material, "nominal", wire.ConstructionPlanNominalInputs)
    previous = []
    for task in approach:
        name = task["task_name"]
        catalogue.ancillary_task_names.append(name)
        catalogue.ancillary_tasks.add(task_name=name, required_predecessors=previous)
        nominal.task_qualifications.add(task_name=name).allowed_combinations.add(
            worker_names=["C2"]
        )
        previous = [name]
    catalogue.ancillary_task_names.sort()
    catalogue.ancillary_tasks.sort(key=lambda t: t.task_name)
    nominal.workers.add(
        worker_name="C2",
        robot_id=manifest.robot_id,
        manifest_sha256=hashlib.sha256(full._raw(manifest)).digest(),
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
    config = _decode(material, "native_initialize", wire.GatewayInitialize)
    config.execution_profile_version = "engram.swarm-demo/execution-profile.v7"
    material["native_initialize"] = full._b64(config)
    material["skills"] = [full._b64(b) for b in skills]
    return material
