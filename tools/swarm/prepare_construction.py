"""Offline installed construction material. No host, grant, policy or dispatch.

The retained private identity is an input; only public IDs enter the output.
Native cooking establishes the exact model digest at tick zero. Qualified route
acceptance remains a separate gate from preparing this complete candidate.
"""

from dataclasses import asdict
import base64
import hashlib
import json
import math
from pathlib import Path
from uuid import UUID

from google.protobuf import struct_pb2
from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import common_pb2 as common, robot_manifest_pb2 as manifest_wire, skill_ir_pb2
from engram_swarm.cad import Design, Pose, WorkerCapability
from engram_swarm.cad.planning_wire import planning_inputs
from engram_swarm.sim import World
from engram_swarm.sim.composition import (
    FULL_PROFILE_SHA256,
    INSTALLED_TUPLES,
    construction_service_components,
    installed_full_routes,
)
from engram_swarm.sim.construction import GOAL_SHA256

ROOT = Path(__file__).resolve().parents[2]
VERSION = "construction-full.v1"
FULL_SCENE_SHA256 = "ef744518957e640ef9a2b62c5c48a6890516944a9a4556b0e7ea6975fd7402e7"


def _json(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def _raw(value):
    return value.SerializeToString(deterministic=True)


def _b64(value):
    return base64.b64encode(value if isinstance(value, bytes) else _raw(value)).decode()


def _struct(value):
    result = struct_pb2.Struct()
    result.update(value)
    return result


def _pose(value):
    x, y, z = value["xyz_m"]
    qx, qy, qz, qw = value["quaternion_xyzw"]
    return wire.Pose(x_m=x, y_m=y, z_m=z, qx=qx, qy=qy, qz=qz, qw=qw)


def _sources(design):
    inspection = design.inspect("design")
    data = {
        "schema_version": 1,
        "recipe_sha256": design.recipe_sha256,
        "toolchain": design.toolchain,
        "source_sha256": design.source_sha256,
        "parts": [asdict(p) for p in inspection.parts],
        "mates": [asdict(m) for m in inspection.mates],
        "assemblies": [asdict(a) for a in inspection.assemblies],
        "tolerances": asdict(inspection.tolerances),
        "frame": "m-kg-s; right-handed Z-up; quaternion xyzw; assembly-local",
    }
    goal, source = _json(asdict(design.goal)), _json(data)
    if (
        hashlib.sha256(goal).hexdigest() != design.goal_sha256
        or hashlib.sha256(source).hexdigest() != design.design_sha256
    ):
        raise ValueError("CAD_PREIMAGE_MISMATCH")
    return goal, source


def _manifest(identity, robot, operations, procedures, profile, model_digest, mechanism_digest):
    name = robot["name"]
    rid = UUID(robot["robot_id"]).bytes
    frames = ["world", name + ".base", name + ".wheel.left", name + ".wheel.right"]
    arm = name in {"A1", "L1", "S1"}
    if arm:
        frames.append(name + ".arm.connector")
    if name in {"C1", "C2", "C3"}:
        frames.append(name + ".lift")
    preimage = _json(
        {
            "schema_version": "engram.swarm-demo/local-full-manifest-declaration.v1",
            "robot_id": robot["robot_id"],
            "robot_name": name,
            "issued_at": identity["not_before"],
            "profile_sha256": profile.sha256,
            "model_sha256": model_digest,
            "mechanisms_sha256": mechanism_digest,
            "operations": operations,
            "classification": "SYNTHETIC_NATIVE_UNCALIBRATED",
            "integrity": "local candidate declaration; protocol signature preimage unspecified",
        }
    )
    m = manifest_wire.RobotManifest(
        robot_id=rid,
        manifest_version=VERSION,
        embodiment_family="mujoco-cartesian-arm-base" if arm else "mujoco-differential-drive-base",
        content_hash=hashlib.sha256(preimage).digest(),
        supported_privacy_classes=[common.PRIVACY_CLASS_SITE_INTERNAL],
    )
    m.issued_at.seconds = identity["not_before"]
    m.software_versions.add(
        name="installed-native-profile",
        version=profile.profile_id,
        content_hash=bytes.fromhex(profile.sha256),
    )
    for frame in frames:
        m.coordinate_frames.add(frame_id=frame)
    m.network_capabilities.CopyFrom(
        manifest_wire.NetworkCapability(site_network_available=True, supported_transports=["uds"])
    )
    m.safety_profile.CopyFrom(
        manifest_wire.SafetyProfile(
            profile_id="construction-native-bounds",
            version=VERSION,
            hard_stop_conditions=[
                "NONFINITE_NATIVE_STATE",
                "ACTUATOR_BOUND_EXCEEDED",
                "CONTACT_DETECTED",
                "OBSTACLE_DETECTED",
                "GRASP_CONSTRAINT_LOST",
                "MOUNTED_PACK_LOST",
            ],
            content_hash=hashlib.sha256(preimage).digest(),
        )
    )
    m.payload_and_reach_limits.CopyFrom(
        _struct(
            {
                "manipulation_payload_kg": 10 if name in {"A1", "L1"} else 5 if name == "S1" else 0,
                "reach_m": 1.3 if arm else 0,
                "cooperative_lift": name in {"A1", "L1"},
                "classification": "synthetic bounded Cartesian gantry; no hardware qualification",
            }
        )
    )
    for op in operations:
        m.skills.add(
            skill_name=op,
            versions=[procedures[op].version],
            procedure_ids=[procedures[op].procedure_id],
            adapter_id="engram-sim/mujoco-swarm-v1",
            status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
        )
    sensors = [
        (
            name + ".odometry",
            "odometry",
            ["world", name + ".base"],
            {
                "sensor_profile_id": "engram.swarm.ideal-own-odometry-rays-contact.v1",
                "valid_for_ticks": 50,
            },
        )
    ]
    sensors.extend(
        (
            name + ".proximity." + suffix,
            "proximity",
            [name + ".base"],
            {"max_range_m": 3.0, "yaw_offset_rad": angle, "valid_for_ticks": 50},
        )
        for suffix, angle in (("front-left", 0.3), ("front", 0), ("front-right", -0.3))
    )
    if arm:
        sensors.append(
            (
                name + ".arm.manipulation",
                "manipulation",
                [name + ".arm.connector"],
                {"sensor_profile_sha256": mechanism_digest, "valid_for_ticks": 50},
            )
        )
    if name in {"C1", "C2", "C3"}:
        sensors.append(
            (
                name + ".lift.joints",
                "joints",
                [name + ".lift"],
                {"sensor_profile_sha256": mechanism_digest, "valid_for_ticks": 50},
            )
        )
    if name == "S1":
        sensors.append(
            (
                "S1.battery-service",
                "battery-service",
                ["S1.base", "S1.arm.connector"],
                {"sensor_profile_sha256": mechanism_digest, "valid_for_ticks": 50},
            )
        )
    if name == "I1":
        sensors.append(
            (
                "I1.construction.inspection",
                "construction-inspection",
                ["I1.base"],
                {
                    "sensor_profile_sha256": profile.sha256,
                    "maximum_view_range_m": 3.0,
                    "valid_for_ticks": 50,
                },
            )
        )
    for sensor, kind, refs, limits in sensors:
        m.sensor_capabilities.add(
            capability_id=sensor,
            modality=kind,
            coordinate_frames=refs,
            limits=_struct(limits),
            maximum_privacy_class=common.PRIVACY_CLASS_SITE_INTERNAL,
            status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
        )
    if operations:
        m.effector_capabilities.add(
            capability_id=name + ".wheel-drive",
            effector_type="differential-drive",
            coordinate_frames=frames[:4],
            limits=_struct(
                {
                    "max_speed_m_s": profile.max_speed_m_s,
                    "max_yaw_rate_rad_s": profile.max_yaw_rate_rad_s,
                    "max_wheel_speed_rad_s": profile.max_wheel_speed_rad_s,
                    "max_motor_torque_nm": profile.max_motor_torque_nm,
                }
            ),
            status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
        )
    if arm:
        m.effector_capabilities.add(
            capability_id=name + ".arm",
            effector_type="cartesian-arm",
            coordinate_frames=[name + ".base", name + ".arm.connector"],
            limits=_struct(
                {
                    "payload_kg": 10 if name in {"A1", "L1"} else 5,
                    "max_tool_force_n": 200,
                    "max_velocity_m_s": 0.15,
                }
            ),
            status=manifest_wire.CAPABILITY_STATUS_AVAILABLE,
        )
    artifact = common.ArtifactVersion(
        name="construction-" + name + "-manifest-storage",
        version="1",
        content_hash=hashlib.sha256(_raw(m)).digest(),
    )
    return m, artifact, preimage


def _scene_sha256(profile_sha256):
    directory = INSTALLED_TUPLES[profile_sha256][0]
    scene_name = directory.name.replace("construction-full-", "construction-full-worksite-")
    scene = json.loads(
        (ROOT / "demo/swarm/assets" / scene_name / "scene-package.json").read_bytes()
    )
    return hashlib.sha256(_json(scene) + b"\n").digest()


def prepare_material(identity, *, profile_sha256=FULL_PROFILE_SHA256):
    """Create reviewable material from one retained identity and installed files."""
    robots = {r["name"]: r for r in identity["robots"]}
    if set(robots) != {"C1", "C2", "C3", "A1", "L1", "I1", "S1"}:
        raise ValueError("ROSTER_MISMATCH")
    ids = {name: UUID(r["robot_id"]).bytes for name, r in robots.items()}
    if any(UUID(bytes=value).version != 7 for value in ids.values()):
        raise ValueError("UUID7_REQUIRED")
    plan = installed_full_routes(profile_sha256)
    design = Design.load_default(accepted_goal_sha256=GOAL_SHA256)
    inspection = design.inspect("design")
    parts = {p.part_name: p for p in inspection.parts}
    components = construction_service_components(bytes.fromhex(profile_sha256))
    world = World("offline-full-material", **components)
    profile = world.profile
    mechanism_digest = components["mechanisms"].sha256
    if world.tick != 0:
        raise ValueError("OFFLINE_WORLD_ADVANCED")
    if {p.part.part_name: asdict(p.pose) for p in components["construction"].parts} != {
        p["part_name"]: p["pose"] for p in plan["original_stock"]
    }:
        # JSON lists and immutable tuples differ structurally; compare canonical bytes.
        actual = _json({p.part.part_name: asdict(p.pose) for p in components["construction"].parts})
        expected = _json({p["part_name"]: p["pose"] for p in plan["original_stock"]})
        if actual != expected:
            raise ValueError("ORIGINAL_STOCK_CHANGED")
    goal_preimage, design_preimage = _sources(design)
    operations = sorted(
        {s["operation"] for p in plan["parents"] for s in p["stages"]} | {"battery_exchange"}
    )
    procedures = {}
    for op in operations:
        procedure = skill_ir_pb2.ProcedureVersion(
            procedure_id=UUID(identity["procedure_id"]).bytes,
            version=VERSION + "." + op,
            goal="Construct the complete frozen CAD goal from original loose stock and inspect all six assemblies.",
        )
        procedure.skill_slots.add(
            slot_name=op, kind=skill_ir_pb2.SKILL_SLOT_KIND_EFFECTOR, compatible_skill_names=[op]
        )
        procedures[op] = procedure
    manifests = {}
    for name, r in robots.items():
        allowed = sorted(
            {
                s["operation"]
                for p in plan["parents"]
                for s in p["stages"]
                if s["robot_name"] == name
                or (
                    name == "L1"
                    and p.get("worker_names") == ["A1", "L1"]
                    and s["operation"]
                    in {"cooperative_pickup", "cooperative_place", "loaded_transport"}
                )
            }
        )
        if name in {"C1", "S1"}:
            allowed = sorted(set(allowed) | {"battery_exchange"})
        manifests[name] = _manifest(
            identity, r, allowed, procedures, profile, world.model_sha256, mechanism_digest
        )
    capabilities = tuple(
        WorkerCapability(
            name,
            hashlib.sha256(_raw(manifests[name][0])).hexdigest(),
            ("assembly",) if name != "I1" else ("inspection",),
            10 if name != "I1" else 0,
            1.3 if name != "I1" else 3,
            Pose((-0.6 if name == "A1" else 0.6 if name == "L1" else 0, -0.5, 0.4)),
            name != "I1",
        )
        for name in ("A1", "L1", "I1")
    )
    catalogue, nominal = planning_inputs(
        design,
        accepted_goal_sha256=GOAL_SHA256,
        trusted_capabilities=capabilities,
        robot_bindings={n: ids[n] for n in ("A1", "L1", "I1")},
        stock_part_names=tuple(parts),
    )
    config = wire.GatewayInitialize(
        scope=wire.Scope(
            **{
                n: UUID(identity[n]).bytes for n in ("tenant_id", "site_id", "mission_id", "run_id")
            },
            purpose=identity["purpose"],
        ),
        run_epoch=1,
        scene_sha256=_scene_sha256(profile_sha256),
        source_profile_sha256=bytes.fromhex(profile.sha256),
        model_sha256=bytes.fromhex(world.model_sha256),
        static_scene_sha256=bytes.fromhex(components["static_scene_sha256"]),
        static_scene_mjcf=components["static_scene_mjcf"].encode(),
        coordinator_generation=1,
        policy_epoch=1,
        max_lease_duration_ns=600000000000,
        mechanisms_profile_sha256=bytes.fromhex(mechanism_digest),
        execution_profile_version="engram.swarm-demo/execution-profile.v6",
    )
    for r in identity["robots"]:
        config.robots.add(
            robot_id=UUID(r["robot_id"]).bytes, robot_name=r["name"], assignment_fence=1
        )
    skills = []
    tasks = []
    zones = {z.name: z for z in profile.zones}
    previous_panel = None
    for parent in plan["parents"]:
        ancillary_previous = (
            [previous_panel]
            if previous_panel and parent.get("worker_names") == ["A1", "L1"]
            else []
        )
        resources = set()
        previous = []
        for stage in parent["stages"]:
            robot = stage["robot_name"]
            kind = stage["operation"]
            joint = parent.get("worker_names") == ["A1", "L1"] and kind in {
                "cooperative_pickup",
                "cooperative_place",
                "loaded_transport",
            }
            b = wire.SimulationSkillBinding(
                task_name=parent["task_name"],
                robot_id=ids[robot],
                procedure=procedures[kind],
                max_duration_ticks=stage.get(
                    "max_duration_ticks", 30000 if kind != "inspect" else 5000
                ),
                max_speed_m_s=stage.get("max_speed_m_s", 0.1),
            )
            request = getattr(b.request, kind)
            if kind == "navigate":
                request.destination_zone = stage["zone_name"]
                z = zones[stage["zone_name"]]
                b.target_pose.CopyFrom(
                    wire.Pose(
                        x_m=z.x_m, y_m=z.y_m, qz=math.sin(z.yaw_rad / 2), qw=math.cos(z.yaw_rad / 2)
                    )
                )
                effect = "simulation.at-zone-stopped"
                resources.add("zone." + z.name)
            elif kind == "inspect":
                request.assembly_name = parent["task_name"]
                effect = "simulation.assembly-inspected"
                q = b.inspection
                q.assembly_name = parent["task_name"]
                q.robot_name = "I1"
                q.sensor_name = "I1.construction.inspection"
                q.sensor_profile_sha256 = bytes.fromhex(profile.sha256)
                q.goal_sha256 = bytes.fromhex(GOAL_SHA256)
                q.design_sha256 = bytes.fromhex(design.design_sha256)
                q.position_tolerance_m = 0.02
                q.orientation_tolerance_rad = math.pi / 60
                q.stopped_velocity_m_s = 0.02
                q.stopped_angular_velocity_rad_s = 0.02
                q.maximum_view_range_m = 3
                q.stable_duration_ticks = 1000
                q.requirement_names.extend(parent["requirement_names"])
                for p in sorted(plan["parents"], key=lambda item: item["task_name"]):
                    if p.get("assembly_name") == parent["task_name"]:
                        q.parts.add(
                            part_name=p["part_name"],
                            target_pose=_pose(p["target_pose"]),
                            minimum_floor_support_force_n=parts[p["part_name"]].mass_kg * 9.81 / 2
                            if p["part_name"].endswith(".base")
                            else 0,
                        )
                resources.add("sensor.I1.construction.inspection")
                resources.update("asset." + p.part_name for p in q.parts)
                q.mate_names.extend(
                    sorted(
                        m.mate_name
                        for m in inspection.mates
                        if m.assembly_name == parent["task_name"]
                    )
                )
            else:
                part = parts[parent["part_name"]]
                request.part_name = part.part_name
                request.grasp_name = part.part_name + ".grasp.0"
                destination = (
                    parent["destination_name"] if kind in {"place", "cooperative_place"} else ""
                )
                if destination:
                    request.destination_name = destination
                    resources.add(
                        ("support." if part.part_name.endswith(".base") else "mate.") + destination
                    )
                if joint:
                    request.partner_robot_id = ids["L1"]
                    request.partner_grasp_name = part.part_name + ".grasp.1"
                    b.cooperative.partner_robot_id = ids["L1"]
                if kind == "loaded_transport":
                    request.destination_zone = stage["zone_name"]
                    request.reverse = stage["reverse"]
                    z = zones[stage["zone_name"]]
                    b.target_pose.CopyFrom(
                        wire.Pose(
                            x_m=z.x_m,
                            y_m=z.y_m,
                            qz=math.sin(z.yaw_rad / 2),
                            qw=math.cos(z.yaw_rad / 2),
                        )
                    )
                    resources.add("zone." + z.name)
                for name, index in [("A1", 0), ("L1", 1)] if joint else [(robot, 0)]:
                    q = (
                        b.cooperative.primary
                        if joint and index == 0
                        else b.cooperative.partner
                        if joint
                        else b.manipulation
                    )
                    q.CopyFrom(
                        wire.SimulationManipulationQualification(
                            robot_name=name,
                            part_name=part.part_name,
                            grasp_name=part.part_name + f".grasp.{index}",
                            grasp_index=index,
                            destination_name=destination,
                            sensor_name=name + ".arm.manipulation",
                            sensor_profile_sha256=bytes.fromhex(mechanism_digest),
                            part_mass_kg=part.mass_kg,
                            position_tolerance_m=0.02,
                            orientation_tolerance_rad=math.pi / 60,
                            stopped_velocity_m_s=0.02,
                            stopped_angular_velocity_rad_s=0.02,
                            max_tool_force_n=200,
                            min_support_force_n=0.05,
                            stable_duration_ticks=1000,
                            max_wall_duration_ns=180000000000,
                            additional_mate_names=parent["additional_mate_names"]
                            if destination
                            else [],
                        )
                    )
                    if destination and part.part_name.endswith(".base"):
                        q.min_support_force_n = part.mass_kg * 9.81 / 2
                        q.support_target_name = destination
                        q.support_target_pose.CopyFrom(_pose(parent["target_pose"]))
                    resources.add("mechanism." + name + ".arm")
                resources.add("asset." + part.part_name)
                resources.update("mate." + m for m in parent["additional_mate_names"])
                suffix = (
                    "supported-released"
                    if destination
                    else "carried-stopped"
                    if kind == "loaded_transport"
                    else "held-stopped"
                )
                effect = "simulation.part-" + ("cooperatively-" if joint else "") + suffix
            if robot == "L1" and kind == "navigate":
                ancillary = "approach-L1-" + parent["task_name"] + "-" + stage["stage_name"]
                b.task_name = ancillary
                tasks.append(
                    dict(
                        task_name=ancillary,
                        resources=sorted(
                            {
                                "zone." + stage["zone_name"],
                            }
                        ),
                    )
                )
                catalogue.ancillary_task_names.append(ancillary)
                catalogue.ancillary_tasks.add(
                    task_name=ancillary, required_predecessors=ancillary_previous
                )
                ancillary_previous = [ancillary]
                nominal.task_qualifications.add(task_name=ancillary).allowed_combinations.add(
                    worker_names=["L1"]
                )
                skills.append(b)
                continue
            if kind == "inspect":
                resources.update("mate." + mate for mate in b.inspection.mate_names)
            b.stage.CopyFrom(
                wire.SimulationTaskStage(
                    stage_name=stage["stage_name"],
                    required_predecessors=previous,
                    expected_predicate=effect,
                    completes_task=stage["completes_task"],
                )
            )
            previous = [stage["stage_name"]]
            skills.append(b)
        tasks.append(dict(task_name=parent["task_name"], resources=sorted(resources)))
        if parent.get("worker_names") == ["A1", "L1"]:
            task = next(t for t in catalogue.tasks if t.task_name == parent["task_name"])
            task.required_predecessors.extend(ancillary_previous)
            task.required_predecessors.sort()
            previous_panel = parent["task_name"]
    for name in ("S1", "C1"):
        nominal.workers.add(
            worker_name=name,
            robot_id=ids[name],
            manifest_sha256=hashlib.sha256(_raw(manifests[name][0])).digest(),
        )
    service = wire.SimulationSkillBinding(
        task_name="service-battery",
        robot_id=ids["S1"],
        procedure=procedures["battery_exchange"],
        max_duration_ticks=100000,
        max_speed_m_s=0.15,
    )
    service.request.battery_exchange.CopyFrom(
        wire.BatteryExchange(
            recipient_robot_id=ids["C1"],
            replacement_pack_name="pack-spare-1",
            depleted_cradle_name="depleted-1",
        )
    )
    service.service.CopyFrom(
        wire.SimulationBatteryServiceQualification(
            recipient_robot_id=ids["C1"],
            recipient_robot_name="C1",
            service_worker_name="S1",
            old_pack_name="pack-C1",
            replacement_pack_name="pack-spare-1",
            depleted_cradle_name="depleted-1",
            service_bay_name="service-bay-1",
            layout_sha256=bytes.fromhex(components["battery_layout"].sha256),
            sensor_name="S1.battery-service",
            sensor_profile_sha256=bytes.fromhex(mechanism_digest),
            position_tolerance_m=0.01,
            orientation_tolerance_rad=0.03,
            stopped_velocity_m_s=0.02,
            stopped_angular_velocity_rad_s=0.03,
            min_old_pack_support_force_n=1,
            min_connector_contact_force_n=0.05,
            postcheck_joint_name="C1.lift.z",
            postcheck_min_peak_position_m=0.04,
            postcheck_return_position_m=0,
            postcheck_position_tolerance_m=0.005,
            min_departure_distance_m=0.75,
            stable_duration_ticks=500,
            max_wall_duration_ns=600000000000,
        )
    )
    skills.append(service)
    tasks.append(
        dict(
            task_name="service-battery",
            resources=sorted(
                {
                    "mechanism.S1.arm",
                    "mechanism.C1.lift",
                    "asset.pack-C1",
                    "asset.pack-spare-1",
                    "service.service-bay-1",
                    "cradle.depleted-1",
                }
            ),
        )
    )
    catalogue.ancillary_task_names.append("service-battery")
    catalogue.ancillary_tasks.add(task_name="service-battery")
    nominal.task_qualifications.add(task_name="service-battery").allowed_combinations.add(
        worker_names=["S1", "C1"]
    )
    catalogue.ancillary_task_names.sort()
    nominal.workers.sort(key=lambda worker: worker.worker_name)
    nominal.task_qualifications.sort(key=lambda task: task.task_name)
    for message, field in ((catalogue, "catalogue_sha256"), (nominal, "inputs_sha256")):
        message.ClearField(field)
        setattr(message, field, hashlib.sha256(_raw(message)).digest())
    verification = wire.SimulationVerificationProfile(
        verifier_profile_sha256=hashlib.sha256(
            _json(
                {
                    "profile": profile.sha256,
                    "rules": "native frozen navigation; manipulation .02m pi/60 .02m/s .02rad/s 2s",
                }
            )
        ).digest(),
        position_tolerance_m=profile.position_tolerance_m,
        heading_tolerance_rad=profile.heading_tolerance_rad,
        stopped_speed_m_s=profile.stopped_speed_m_s,
        stopped_yaw_rate_rad_s=profile.stopped_yaw_rate_rad_s,
        stopped_duration_ticks=profile.settle_ticks,
        max_observation_age_ticks=50,
        max_position_uncertainty_m=0.001,
    )
    return dict(
        schema_version="engram.swarm-demo/installed-run-material.v1",
        native_initialize=_b64(config),
        skills=[_b64(s) for s in skills],
        tasks=tasks,
        manifests=[
            dict(
                robot_name=r["name"],
                manifest=_b64(manifests[r["name"]][0]),
                artifact=_b64(manifests[r["name"]][1]),
                declaration_preimage=_b64(manifests[r["name"]][2]),
            )
            for r in identity["robots"]
        ],
        goal_preimage=_b64(goal_preimage),
        design_preimage=_b64(design_preimage),
        verification=_b64(verification),
        catalogue=_b64(catalogue),
        nominal=_b64(nominal),
    )


def main():
    import argparse
    from tools.swarm import import_assets as assets
    from tools.swarm.launch import retain

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("identity", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument(
        "--navigation-v14", action="store_true", help="prepare the explicit v14 navigation tuple"
    )
    args = parser.parse_args()
    with (
        assets.directory(args.identity.parent) as parent,
        assets.local_file(parent, args.identity.name) as source,
    ):
        raw = source.read(65537)
    if len(raw) > 65536:
        raise ValueError("IDENTITY_BYTE_LIMIT")
    from engram_swarm.sim.profiles import NAVIGATION_PROFILE_SHA256

    material = prepare_material(
        assets.strict_json(raw),
        profile_sha256=NAVIGATION_PROFILE_SHA256 if args.navigation_v14 else FULL_PROFILE_SHA256,
    )
    retain(args.output.parent, args.output.name, _json(material))
    print(
        json.dumps(
            {
                "material_sha256": hashlib.sha256(_json(material)).hexdigest(),
                "parents": len(material["tasks"]),
                "skills": len(material["skills"]),
            }
        )
    )


if __name__ == "__main__":
    main()
