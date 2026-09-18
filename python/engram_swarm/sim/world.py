"""One authoritative MuJoCo world. This module never verifies canonical effects.

Only trusted transport calls this interface. Sensor samples are distinct from
presentation poses; neither exposes mutable native state arrays to agents.
"""

from __future__ import annotations

from dataclasses import asdict, dataclass, replace
import hashlib
import json
import math
from pathlib import Path
from typing import TYPE_CHECKING
import xml.etree.ElementTree as ET

import mujoco
import numpy as np

from .controllers import CommandStatus, DriveController, MotionCommand
from .profiles import PhysicsError, WorldProfile, load_profile
from .proximity import external_ray

if TYPE_CHECKING:
    from engram_swarm.controllers.carrier import CarrierSupportTarget
    from .construction import Construction
    from .energy import EnergyObservation, EnergyProfile, EnergySnapshot
    from .wear import WearProfile, WearObservation
    from .mechanisms import Mechanisms
    from engram_swarm.controllers.manipulation import (
        LiftCommand,
        ManipulationCommand,
        MechanismObservation,
        SupportTarget,
        CooperativeManipulationCommand,
        CooperativeStatus,
    )


@dataclass(frozen=True)
class Pose:
    x_m: float
    y_m: float
    z_m: float
    quaternion_xyzw: tuple[float, float, float, float]

    @property
    def yaw_rad(self) -> float:
        x, y, z, w = self.quaternion_xyzw
        return math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z))


@dataclass(frozen=True)
class ProximityReading:
    frame_name: str
    range_m: float
    max_range_m: float


@dataclass(frozen=True)
class RobotSample:
    robot_name: str
    execution_id: str | None
    run_id: str
    epoch: int
    tick: int
    pose: Pose
    speed_m_s: float
    yaw_rate_rad_s: float
    proximity: tuple[ProximityReading, ...]
    contact_count: int
    non_support_contact_count: int
    contact_normal_force_n: float
    wheel_positions_rad: tuple[float, float]
    wheel_velocities_rad_s: tuple[float, float]
    motor_torques_nm: tuple[float, float]
    source_profile_sha256: str
    sensor_profile_id: str = "engram.swarm.ideal-own-odometry-rays-contact.v1"


@dataclass(frozen=True)
class BodyPose:
    body_name: str
    pose: Pose


@dataclass(frozen=True)
class WorldFrame:
    run_id: str
    epoch: int
    tick: int
    dt_numerator: int
    dt_denominator: int
    robots: tuple[RobotSample, ...]
    presentation: tuple[BodyPose, ...]
    commands: tuple[CommandStatus, ...]


@dataclass(frozen=True)
class BodyDynamics:
    body_name: str
    mass_kg: float
    inertial_pose: Pose
    principal_inertia_kg_m2: tuple[float, float, float]


@dataclass(frozen=True)
class VisualGeometry:
    name: str
    body_name: str
    kind: str
    size_m: tuple[float, float, float]
    local_pose: Pose
    rgba: tuple[float, float, float, float]


@dataclass(frozen=True)
class VisualMesh:
    """Actual compiled mesh, in its geom frame; presentation audience only."""

    name: str
    body_name: str
    vertices_m: tuple[tuple[float, float, float], ...]
    triangles: tuple[tuple[int, int, int], ...]
    local_pose: Pose
    rgba: tuple[float, float, float, float]


@dataclass(frozen=True)
class Contact:
    geometry_names: tuple[str, str]
    distance_m: float
    position_m: tuple[float, float, float]
    normal_force_n: float


@dataclass(frozen=True)
class EvaluatorSnapshot:
    """Private diagnostic copies; never serialize into an agent observation."""

    run_id: str
    epoch: int
    tick: int
    engine_version: str
    source_profile_sha256: str
    model_sha256: str
    qpos: tuple[float, ...]
    qvel: tuple[float, ...]
    qacc: tuple[float, ...]
    wheel_controls_rad_s: tuple[float, ...]
    actuator_forces_nm: tuple[float, ...]
    bodies: tuple[BodyDynamics, ...]
    contacts: tuple[Contact, ...]
    fault_reason: str | None
    audience: str = "PRIVATE_EVALUATOR"


@dataclass(frozen=True)
class NativeCheckpoint:
    """Private complete native integration/model export; never an agent reading."""

    model_mjb: bytes
    integration_state_le_f64: bytes
    state_spec: int
    state_count: int
    metadata_json: bytes


def _numbers(values) -> str:
    return " ".join(str(float(value)) for value in values)


def _static_world(profile: WorldProfile, mjcf: str, expected_sha256: str) -> ET.Element:
    """Accept only the hash-bound static box recipe used by the authored scene."""

    def reject(reason: str) -> None:
        raise PhysicsError("INVALID_SCENE", reason)

    if not isinstance(mjcf, str) or len(mjcf.encode()) > 1_000_000:
        reject("SCENE_SIZE_OUT_OF_BOUNDS")
    if hashlib.sha256(mjcf.encode()).hexdigest() != expected_sha256:
        reject("SCENE_DIGEST_MISMATCH")
    if "<!" in mjcf:
        reject("XML_DECLARATIONS_FORBIDDEN")
    try:
        root = ET.fromstring(mjcf)
    except ET.ParseError as error:
        raise PhysicsError("INVALID_SCENE", "MALFORMED_XML") from error
    if (
        root.tag != "mujoco"
        or set(root.attrib) - {"model"}
        or [n.tag for n in root] != ["option", "worldbody"]
    ):
        reject("STATIC_RECIPE_ONLY")
    option, world = root
    if (
        set(option.attrib) != {"timestep", "gravity"}
        or len(option)
        or world.attrib
        or not 1 <= len(world) <= 256
    ):
        reject("STATIC_RECIPE_ONLY")

    def numbers(raw: str, count: int) -> tuple[float, ...]:
        try:
            values = tuple(map(float, raw.split()))
        except ValueError as error:
            raise PhysicsError("INVALID_SCENE", "INVALID_NUMBER") from error
        if len(values) != count or not all(math.isfinite(v) for v in values):
            reject("INVALID_NUMBER")
        return values

    if numbers(option.attrib["timestep"], 1) != (profile.dt,) or numbers(
        option.attrib["gravity"], 3
    ) != (0.0, 0.0, -9.81):
        reject("PHYSICS_PROFILE_MISMATCH")
    geometry = {}
    for geom in world:
        if (
            geom.tag != "geom"
            or len(geom)
            or set(geom.attrib) - {"name", "type", "pos", "size", "quat", "rgba", "friction"}
        ):
            reject("STATIC_BOXES_ONLY")
        name = geom.get("name", "")
        if (
            not name
            or len(name) > 100
            or "." in name
            or name in geometry
            or geom.get("type") != "box"
        ):
            reject("STATIC_BOXES_ONLY")
        position = numbers(geom.get("pos", ""), 3)
        size = numbers(geom.get("size", ""), 3)
        quaternion = numbers(geom.get("quat", "1 0 0 0"), 4)
        rgba = numbers(geom.get("rgba", ""), 4)
        friction = numbers(geom.get("friction", "1 0.005 0.0001"), 3)
        if (
            not all(0 < v <= 100 for v in size)
            or not all(abs(v) <= 100 for v in position)
            or not all(0 <= v <= 1 for v in rgba)
            or rgba[3] != 1
            or not all(0 <= v <= 10 for v in friction)
            or quaternion != (1.0, 0.0, 0.0, 0.0)
        ):
            reject("UNQUALIFIED_BOX_PARAMETERS")
        geometry[name] = (position, size)
    if geometry.get("floor") != ((0.0, 0.0, -0.15), (*profile.pad_half_size_m, 0.15)):
        reject("FLOOR_PROFILE_MISMATCH")
    for obstacle in profile.obstacles:
        if geometry.get(obstacle.name) != (obstacle.position_m, obstacle.half_size_m):
            reject("OBSTACLE_PROFILE_MISMATCH")
    return world


def _model_xml(profile: WorldProfile, static_world: ET.Element | None = None) -> str:
    root = ET.Element("mujoco", model=profile.profile_id)
    ET.SubElement(root, "compiler", angle="radian", inertiafromgeom="true")
    ET.SubElement(
        root,
        "option",
        timestep=str(profile.dt),
        gravity="0 0 -9.81",
        integrator="implicitfast",
        iterations="50",
    )
    world = ET.SubElement(root, "worldbody") if static_world is None else static_world
    if static_world is not None:
        root.append(world)
    else:
        ET.SubElement(
            world,
            "geom",
            name="authored-pad",
            type="box",
            size=_numbers((*profile.pad_half_size_m, 0.15)),
            pos="0 0 -0.15",
            friction="0.8 0.005 0.0001",
            rgba="0.35 0.38 0.40 1",
        )
        for obstacle in profile.obstacles:
            ET.SubElement(
                world,
                "geom",
                name=obstacle.name,
                type="box",
                size=_numbers(obstacle.half_size_m),
                pos=_numbers(obstacle.position_m),
                rgba="0.75 0.22 0.18 1",
            )
    actuators = ET.SubElement(root, "actuator")
    sensors = ET.SubElement(root, "sensor")
    for robot in profile.robots:
        name = robot.name
        body = ET.SubElement(
            world,
            "body",
            name=f"{name}.base",
            pos=_numbers((*robot.start_xy_m, 0.22)),
            quat=_numbers(
                (math.cos(robot.start_yaw_rad / 2), 0, 0, math.sin(robot.start_yaw_rad / 2))
            ),
        )
        ET.SubElement(body, "freejoint", name=f"{name}.free")
        ET.SubElement(
            body,
            "geom",
            name=f"{name}.chassis",
            type="box",
            size=_numbers(robot.half_size_m),
            mass=str(robot.chassis_mass_kg),
            rgba=_numbers(robot.rgba),
        )
        ET.SubElement(
            body,
            "geom",
            name=f"{name}.sensor-mast",
            type="box",
            size="0.03 0.03 0.20",
            pos="-0.12 0 0.24",
            mass="0.4",
            rgba="0.15 0.17 0.19 1",
        )
        for x in (-0.29, 0.29):
            ET.SubElement(
                body,
                "geom",
                name=f"{name}.caster.{x}",
                type="sphere",
                size="0.035",
                pos=_numbers((x, 0, -0.185)),
                mass="0.2",
                priority="1",
                friction="0.001 0.0001 0.0001",
                rgba="0.1 0.1 0.1 1",
            )
        for side, y in (("left", profile.track_width_m / 2), ("right", -profile.track_width_m / 2)):
            wheel_name = f"{name}.wheel.{side}"
            wheel = ET.SubElement(
                body, "body", name=wheel_name, pos=_numbers((0, y, profile.wheel_radius_m - 0.22))
            )
            ET.SubElement(
                wheel,
                "joint",
                name=wheel_name,
                type="hinge",
                axis="0 1 0",
                damping="0.05",
                armature="0.01",
            )
            ET.SubElement(
                wheel,
                "geom",
                name=wheel_name,
                type="cylinder",
                size=_numbers((profile.wheel_radius_m, profile.wheel_half_width_m)),
                quat="0.7071067811865476 0.7071067811865476 0 0",
                mass=str(profile.wheel_mass_kg),
                priority="1",
                friction="1.2 0.005 0.0001",
                rgba="0.08 0.09 0.10 1",
            )
            ET.SubElement(
                actuators,
                "velocity",
                name=wheel_name,
                joint=wheel_name,
                kv=str(profile.velocity_gain),
                ctrllimited="true",
                ctrlrange=_numbers((-profile.max_wheel_speed_rad_s, profile.max_wheel_speed_rad_s)),
                forcelimited="true",
                forcerange=_numbers((-profile.max_motor_torque_nm, profile.max_motor_torque_nm)),
            )
            ET.SubElement(sensors, "jointpos", name=f"{wheel_name}.position", joint=wheel_name)
            ET.SubElement(sensors, "jointvel", name=f"{wheel_name}.velocity", joint=wheel_name)
        for kind, suffix in (
            ("framepos", "position"),
            ("framequat", "quaternion"),
            ("framelinvel", "velocity"),
            ("frameangvel", "angular-velocity"),
        ):
            ET.SubElement(
                sensors, kind, name=f"{name}.{suffix}", objtype="xbody", objname=f"{name}.base"
            )
    return ET.tostring(root, encoding="unicode")


class World:
    """Single-thread-owned simulation; transport owns authorization and durability."""

    def __init__(
        self,
        run_id: str,
        epoch: int = 1,
        profile: WorldProfile | None = None,
        *,
        static_scene_mjcf: str | None = None,
        static_scene_sha256: str | None = None,
        construction: Construction | None = None,
        energy_profile: EnergyProfile | None = None,
        charging_layout=None,
        battery_layout=None,
        module_layout=None,
        wear_profile: WearProfile | None = None,
        mechanisms: Mechanisms | None = None,
        support_targets: tuple[SupportTarget, ...] = (),
        carrier_supports: tuple[CarrierSupportTarget, ...] = (),
        loaded_single_yaw_rate_rad_s: float = 0.15,
        loaded_settle_band_alignment: bool = False,
        loaded_stopped_target_settling: bool = False,
        stow_after_release: bool = False,
        pickup_clearance_part_names: tuple[str, ...] = (),
        release_stow_part_names: tuple[str, ...] | None = None,
        pickup_lateral_targets: tuple[tuple[str, float], ...] = (),
        proximity_self_filter: bool = False,
    ):
        self.profile = profile or load_profile()
        self.profile.validate()
        if type(proximity_self_filter) is not bool:
            raise PhysicsError("UNSUPPORTED_PROFILE", "INVALID_PROXIMITY_SELF_FILTER")
        if type(loaded_settle_band_alignment) is not bool:
            raise PhysicsError("UNSUPPORTED_PROFILE", "INVALID_ALIGNMENT_PROFILE")
        self._loaded_settle_band_alignment = loaded_settle_band_alignment
        if type(loaded_stopped_target_settling) is not bool:
            raise PhysicsError("UNSUPPORTED_PROFILE", "INVALID_SETTLING_PROFILE")
        self._loaded_stopped_target_settling = loaded_stopped_target_settling
        self._proximity_self_filter = proximity_self_filter
        self.sensor_profile_id = (
            "engram.swarm.ideal-own-subtree-rays-contact.v2"
            if proximity_self_filter
            else "engram.swarm.ideal-own-odometry-rays-contact.v1"
        )
        if (
            not isinstance(run_id, str)
            or not 1 <= len(run_id) <= 128
            or type(epoch) is not int
            or epoch < 1
        ):
            raise PhysicsError("INVALID_RUN", "RUN_AND_POSITIVE_EPOCH_REQUIRED")
        if mujoco.__version__ != self.profile.engine_version:
            raise PhysicsError("UNSUPPORTED_PROFILE", "ENGINE_VERSION_MISMATCH")
        self.run_id, self.epoch, self.tick = run_id, epoch, 0
        if static_scene_mjcf is None and static_scene_sha256 is not None:
            raise PhysicsError("INVALID_SCENE", "SCENE_BYTES_REQUIRED")
        static_world = (
            None
            if static_scene_mjcf is None
            else _static_world(self.profile, static_scene_mjcf, static_scene_sha256)
        )
        self.static_scene_sha256 = static_scene_sha256
        self.mjcf = _model_xml(self.profile, static_world)
        self.construction_sha256 = None
        self._construction = construction
        if construction is not None:
            from .construction import Construction

            if not isinstance(construction, Construction):
                raise PhysicsError("INVALID_CONSTRUCTION", "TRUSTED_CONSTRUCTION_REQUIRED")
            root = ET.fromstring(self.mjcf)
            construction.compose(root, self.profile.sha256, self.static_scene_sha256)
            self.mjcf = ET.tostring(root, encoding="unicode")
            self.construction_sha256 = construction.sha256
        self._manipulation = None
        self._battery_layout = battery_layout
        self._battery_service = None
        self._transport = None
        self._loaded_single_yaw_rate_rad_s = loaded_single_yaw_rate_rad_s
        if battery_layout is not None:
            from .batteries import MobileBatteryLayout

            if not isinstance(battery_layout, MobileBatteryLayout) or mechanisms is None:
                raise PhysicsError(
                    "INVALID_BATTERY_LAYOUT", "TRUSTED_LAYOUT_AND_MECHANISMS_REQUIRED"
                )
            root = ET.fromstring(self.mjcf)
            battery_layout.compose(root, self.profile)
            self.mjcf = ET.tostring(root, encoding="unicode")
            support_targets = support_targets + battery_layout.destinations
        mechanism_bindings = None
        if mechanisms is not None:
            from .mechanisms import Mechanisms

            if not isinstance(mechanisms, Mechanisms):
                raise PhysicsError("INVALID_MECHANISM", "TRUSTED_MECHANISMS_REQUIRED")
            root = ET.fromstring(self.mjcf)
            mechanism_bindings = mechanisms.compose(root, construction)
            if battery_layout is not None:
                mechanism_bindings = battery_layout.bind_mechanisms(root, mechanism_bindings)
            self.mjcf = ET.tostring(root, encoding="unicode")
        elif support_targets or carrier_supports:
            raise PhysicsError("INVALID_MECHANISM", "MECHANISMS_DISABLED")
        self._module_layout = module_layout
        self._module_service = None
        if module_layout is not None:
            from .module_layout import ModuleLayout

            if (
                not isinstance(module_layout, ModuleLayout)
                or mechanism_bindings is None
                or battery_layout is not None
                or construction is not None
                or charging_layout is not None
                or energy_profile is not None
                or wear_profile is None
            ):
                raise PhysicsError("INVALID_MODULE_LAYOUT", "COMPONENT_TUPLE_REQUIRED")
            root = ET.fromstring(self.mjcf)
            mechanism_bindings = module_layout.compose(root, mechanism_bindings)
            support_targets += module_layout.destinations
            self.mjcf = ET.tostring(root, encoding="unicode")
        if battery_layout is not None:
            root = ET.fromstring(self.mjcf)
            inventory_energy = battery_layout.energy_profile_from_actuators(
                tuple(element.attrib["name"] for element in root.findall("./actuator/*"))
            )
            if energy_profile is None:
                energy_profile = inventory_energy
            else:
                from .energy import EnergyProfile

                if not isinstance(energy_profile, EnergyProfile):
                    raise PhysicsError("INVALID_BATTERY_LAYOUT", "ENERGY_PROFILE_TYPE")
                energy_profile.validate()
                expected = replace(
                    inventory_energy,
                    profile_id=energy_profile.profile_id,
                    robots=tuple(
                        replace(robot, connector_geom=robot.robot_name + ".charge-port")
                        for robot in inventory_energy.robots
                    ),
                    chargers=energy_profile.chargers,
                    pack_charge_ports=energy_profile.pack_charge_ports,
                )
                if (
                    battery_layout.configuration["schema_version"]
                    != "engram.swarm.mobile-service-geometry.v3"
                    or charging_layout is None
                    or energy_profile != expected
                ):
                    raise PhysicsError("INVALID_BATTERY_LAYOUT", "ENERGY_INVENTORY_MISMATCH")
        self._charging = None
        self._charging_layout = charging_layout
        if charging_layout is not None:
            from .chargers import ChargingLayout

            if not isinstance(charging_layout, ChargingLayout) or energy_profile is None:
                raise PhysicsError("INVALID_CHARGER", "CHARGING_ENERGY_PROFILE_REQUIRED")
            root = ET.fromstring(self.mjcf)
            charging_layout.compose(root, self.profile, energy_profile)
            self.mjcf = ET.tostring(root, encoding="unicode")
        self.model_sha256 = hashlib.sha256(self.mjcf.encode()).hexdigest()
        self._model = mujoco.MjModel.from_xml_string(self.mjcf)
        self._data = mujoco.MjData(self._model)
        self._robots = {robot.name: robot for robot in self.profile.robots}
        self._zones = {zone.name: zone for zone in self.profile.zones}
        self._commands: dict[str, DriveController] = {}
        self._active: dict[str, DriveController] = {}
        self._body_ids = {name: self._model.body(f"{name}.base").id for name in self._robots}
        self._free_qpos = tuple(
            int(self._model.joint(f"{name}.free").qposadr[0]) for name in self._robots
        )
        self._free_dof = tuple(
            int(self._model.joint(f"{name}.free").dofadr[0]) for name in self._robots
        )
        self._floor_id = self._model.geom("authored-pad" if static_world is None else "floor").id
        self._actuators = {
            name: tuple(
                self._model.actuator(f"{name}.wheel.{side}").id for side in ("left", "right")
            )
            for name in self._robots
        }
        self._wheel_actuator_ids = np.array([i for ids in self._actuators.values() for i in ids])
        self._fault_reason: str | None = None
        mujoco.mj_forward(self._model, self._data)
        if mechanism_bindings is not None:
            from engram_swarm.controllers.manipulation import ManipulationController

            self._manipulation = ManipulationController(
                self._model,
                self._data,
                mechanism_bindings,
                destinations=support_targets,
                carrier_supports=carrier_supports,
                world_profile=self.profile,
                stow_after_release=stow_after_release,
                pickup_clearance_part_names=pickup_clearance_part_names,
                release_stow_part_names=release_stow_part_names,
                pickup_lateral_targets=pickup_lateral_targets,
            )
        self._check_native_state()
        self._forward_controls: bytes | None = None
        self._forward_state: tuple[bytes, ...] | None = None
        if construction is not None:
            part_bodies = {self._model.body(item.body_name).id for item in construction.parts}
            if any(
                int(self._model.geom_bodyid[g]) in part_bodies
                for contact in self._data.contact
                for g in contact.geom
            ):
                raise PhysicsError("INVALID_CONSTRUCTION", "INITIAL_PART_CONTACT")
        self._wear = None
        if wear_profile is not None:
            from .wear import WearSystem

            self._wear = WearSystem(self._model, wear_profile)
            self._wear_source_sha256 = hashlib.sha256(
                Path(__file__).with_name("wear.py").read_bytes()
            ).hexdigest()
            mujoco.mj_forward(self._model, self._data)

        self._energy = None
        self._energy_profile = energy_profile
        if energy_profile is not None:
            from .energy import EnergySystem

            self._energy = EnergySystem(
                self._model, energy_profile, run_id=self.run_id, epoch=self.epoch
            )
            if {r.robot_name for r in energy_profile.robots} != set(self._robots):
                raise PhysicsError("INVALID_ENERGY", "ENERGY_ROBOT_BINDING")
            for robot in energy_profile.robots:
                for name in robot.actuator_names:
                    actuator = self._model.actuator(name).id
                    joint = int(self._model.actuator_trnid[actuator, 0])
                    body = int(self._model.jnt_bodyid[joint])
                    if self._model.body_rootid[body] != self._body_ids[robot.robot_name]:
                        raise PhysicsError("INVALID_ENERGY", "ENERGY_ACTUATOR_OWNERSHIP")
            self._energy_source_sha256 = hashlib.sha256(
                Path(__file__).with_name("energy.py").read_bytes()
            ).hexdigest()

        if charging_layout is not None:
            from engram_swarm.controllers.docking import DockingController

            self._charging = DockingController(self, charging_layout)

    def carrier_observation(self, robot_name):
        self._require_healthy()
        return {"tick": self.tick, **self._mechanisms_required().carriers.observation(robot_name)}

    def submit_transport(self, command):
        """Trusted bounded loaded travel; canonical joint reservations are separate."""
        from engram_swarm.controllers.transport import LoadedTransport

        self._require_healthy()
        if self._transport is None:
            self._transport = LoadedTransport(
                self,
                self._loaded_single_yaw_rate_rad_s,
                settle_band_alignment=self._loaded_settle_band_alignment,
                stopped_target_settling=self._loaded_stopped_target_settling,
            )
        return self._transport.submit(command)

    def transport_status(self, execution_id):
        if self._transport is None:
            raise PhysicsError("UNKNOWN_EXECUTION", "EXECUTION_NOT_ACCEPTED")
        return self._transport.status(execution_id)

    def cancel_transport(self, execution_id):
        self._require_healthy()
        self.transport_status(execution_id)
        return self._transport.cancel(execution_id)

    def _transport_exclusion(self, robot_name, execution_id):
        if self._transport is not None:
            self._transport.exclusion(robot_name, execution_id)

    def _module_service_required(self):
        self._require_healthy()
        if self._module_layout is None:
            raise PhysicsError("INVALID_MODULE_SERVICE", "MODULE_LAYOUT_REQUIRED")
        if self._module_service is None:
            from engram_swarm.controllers.module_service import ModuleService

            self._module_service = ModuleService(
                self._model, self._data, self._mechanisms_required()
            )
            self._module_service.tick = self.tick
        return self._module_service

    def module_service_reading(self):
        """Measured component state, not operational eligibility or ground wear."""
        return self._module_service_required().reading()

    def submit_module_repair(self, command):
        """Separate native component; successful postcheck grants no capability."""
        from engram_swarm.controllers.module_service import RepairCommand

        if not isinstance(command, RepairCommand) or not isinstance(command.execution_id, str):
            raise PhysicsError("INVALID_MODULE_SERVICE", "COMMAND_TYPE")
        service = self._module_service_required()
        if service.command is None:
            if any(
                key == command.execution_id or key.startswith(command.execution_id + ":")
                for key in (*self._commands, *self._manipulation.executions)
            ):
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            for name in ("A1", "S1"):
                active = self._active.get(name)
                if active and not active.terminal:
                    raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
                sample = self.observe(name)
                if sample.speed_m_s > 0.02 or abs(sample.yaw_rate_rad_s) > 0.05:
                    raise PhysicsError("ROBOT_BUSY", "STATIONARY_BASE_REQUIRED")
        return service.submit(command, self.tick)

    def cancel_module_repair(self, execution_id):
        return self._module_service_required().cancel(execution_id)

    def submit_battery_exchange(self, command):
        """Trusted native finite exchange; no canonical authority or restart claim."""
        from engram_swarm.controllers.battery_service import MobileBatteryService, ExchangeCommand

        self._require_healthy()
        if self._battery_layout is None:
            raise PhysicsError("INVALID_BATTERY_SERVICE", "MOBILE_SERVICE_DISABLED")
        if not isinstance(command, ExchangeCommand) or not isinstance(command.execution_id, str):
            raise PhysicsError("INVALID_BATTERY_SERVICE", "COMMAND_TYPE")
        if self._battery_service is None:
            for name in ("C1", "S1"):
                self._manipulation.carriers.exclusion(name)
                self._transport_exclusion(name, command.execution_id)
                drive = self._active.get(name)
                if (
                    (drive and not drive.terminal)
                    or name in self._manipulation.active
                    or name in self._manipulation.attachments
                ):
                    raise PhysicsError("ROBOT_BUSY", "SERVICE_RESOURCES_BUSY")
                if self._charging is not None and name in self._charging.active:
                    raise PhysicsError("ROBOT_BUSY", "SERVICE_RESOURCES_BUSY")
            if self._manipulation._lift_load(self._manipulation.robots["C1"]) > 1:
                raise PhysicsError("ROBOT_BUSY", "RECIPIENT_CARGO_MUST_BE_SET_DOWN")
            if (
                command.execution_id in self._commands
                or command.execution_id in self._manipulation.executions
            ):
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            service = MobileBatteryService(self)
            result = service.submit(command, self.tick)
            self._battery_service = service
            return result
        return self._battery_service.submit(command, self.tick)

    def battery_exchange_status(self):
        if self._battery_service is None:
            raise PhysicsError("UNKNOWN_EXECUTION", "BATTERY_SERVICE_NOT_FOUND")
        return self._battery_service.status()

    def battery_service_observation(self):
        self.battery_exchange_status()
        self._require_healthy()
        service = self._battery_service
        return {
            "status": asdict(service.status()),
            "stand": service.stand_observation(),
            "old_pack": service.connector_observation("pack-C1"),
            "replacement_pack": service.connector_observation("pack-spare-1"),
        }

    def battery_service_reading(self):
        """Fresh physical service evidence; never an authoritative Outcome."""
        self._require_healthy()
        self.battery_exchange_status()
        from .service_observation import observe_service

        return observe_service(self._battery_service)

    def cancel_battery_exchange(self, execution_id):
        self.battery_exchange_status()
        return self._battery_service.cancel(execution_id)

    def _service_exclusion(self, robot_name, execution_id):
        module = self._module_service
        if module is not None and module.command is not None:
            if execution_id == module.command.execution_id or execution_id.startswith(
                module.command.execution_id + ":"
            ):
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            if robot_name in {"A1", "S1"}:
                raise PhysicsError("ROBOT_BUSY", "MODULE_REQUALIFICATION_REQUIRED")
        service = self._battery_service
        if service is not None and service.mobile_command is not None:
            if execution_id == service.mobile_command.execution_id or execution_id.startswith(
                service.mobile_command.execution_id + ":"
            ):
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            if robot_name in {"C1", "S1"} and service.stage != "RELEASED":
                raise PhysicsError("ROBOT_BUSY", "BATTERY_SERVICE_ACTIVE")

    def submit_dock(self, command) -> CommandStatus:
        """Trusted bounded docking request; station ownership is local exclusion only."""
        from engram_swarm.controllers.docking import DockCommand

        if (
            not isinstance(command, DockCommand)
            or not isinstance(command.execution_id, str)
            or not isinstance(command.robot_name, str)
        ):
            raise PhysicsError("INVALID_COMMAND", "DOCK_COMMAND")
        self._require_healthy()
        if self._charging is None:
            raise PhysicsError("INVALID_CHARGER", "CHARGING_DISABLED")
        if command.execution_id in self._commands or (
            self._manipulation is not None and command.execution_id in self._manipulation.executions
        ):
            raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        if command.execution_id in self._charging.commands:
            return self._charging.submit(command)
        if self._manipulation is not None:
            self._manipulation.carriers.exclusion(command.robot_name)
        self._transport_exclusion(command.robot_name, command.execution_id)
        self._service_exclusion(command.robot_name, command.execution_id)
        active = self._active.get(command.robot_name)
        if (active is not None and not active.terminal) or (
            self._manipulation is not None
            and (
                command.robot_name in self._manipulation.active
                or command.robot_name in self._manipulation.attachments
            )
        ):
            raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
        if (
            command.robot_name in self._robots
            and self._robots[command.robot_name].parked_replacement
        ):
            raise PhysicsError("PARKED_REPLACEMENT", "REJOIN_NOT_IMPLEMENTED")
        return self._charging.submit(command)

    def dock_status(self, execution_id: str) -> CommandStatus:
        if self._charging is None or execution_id not in self._charging.statuses:
            raise PhysicsError("UNKNOWN_EXECUTION", "DOCK_NOT_FOUND")
        return self._charging.statuses[execution_id]

    def cancel_dock(self, execution_id: str) -> CommandStatus:
        self.dock_status(execution_id)
        return self._charging.cancel(execution_id)

    @property
    def sim_time_s(self) -> float:
        return float(self._data.time)

    def wear_observation(self, module_id: str) -> WearObservation:
        """Measured actuator symptoms; ground wear stays in private cuts."""
        self._require_healthy()
        if self._wear is None:
            raise PhysicsError("INVALID_WEAR", "WEAR_DISABLED")
        return self._wear.observation(module_id)

    def energy_observation(self, robot_name: str) -> EnergyObservation:
        """Declared local estimate; no canonical/public transport is implied."""
        self._require_healthy()
        if self._energy is None:
            raise PhysicsError("INVALID_ENERGY", "ENERGY_DISABLED")
        return self._energy.observation(robot_name)

    def energy_snapshot(self) -> EnergySnapshot | None:
        """Private accounting copy, including after fault; never an agent input."""
        return None if self._energy is None else self._energy.snapshot()

    def submit_mechanism(
        self, command: LiftCommand | ManipulationCommand | CooperativeManipulationCommand
    ) -> CommandStatus | CooperativeStatus:
        """Trusted native dispatch only; never grants canonical execution authority."""
        from engram_swarm.controllers.manipulation import (
            LiftCommand,
            ManipulationCommand,
            CooperativeManipulationCommand,
        )

        controller = self._mechanisms_required()
        if not isinstance(
            command, (LiftCommand, ManipulationCommand, CooperativeManipulationCommand)
        ):
            raise PhysicsError("INVALID_COMMAND", "MECHANISM_COMMAND_REQUIRED")
        if not isinstance(command.execution_id, str):
            raise PhysicsError("INVALID_COMMAND", "EXECUTION_ID_REQUIRED")
        if command.execution_id in self._commands:
            raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        if self._charging is not None:
            if command.execution_id in self._charging.commands:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        new_command = command.execution_id not in controller.executions
        if new_command:
            self._require_healthy()
            names = (
                command.robot_names
                if isinstance(command, CooperativeManipulationCommand)
                else (command.robot_name,)
            )
            if not isinstance(names, tuple) or not all(isinstance(name, str) for name in names):
                raise PhysicsError("INVALID_COMMAND", "MECHANISM_WORKER_NAMES")
            carrier = controller.carriers.handoff_carrier(command)
            if carrier is not None:
                self._transport_exclusion(carrier, command.execution_id)
                self._service_exclusion(carrier, command.execution_id)
                drive = self._active.get(carrier)
                if (
                    (drive and not drive.terminal)
                    or carrier in controller.active
                    or (self._charging is not None and carrier in self._charging.active)
                    or not controller.carriers.stationary(carrier)
                ):
                    raise PhysicsError("ROBOT_BUSY", "CARRIER_STATIONARY_REQUIRED")
            for name in names:
                controller.carriers.exclusion(name)
                self._transport_exclusion(name, command.execution_id)
                self._service_exclusion(name, command.execution_id)
                if self._charging is not None and name in self._charging.active:
                    raise PhysicsError("ROBOT_BUSY", "DOCK_EXECUTION_ACTIVE")
                drive = self._active.get(name)
                if drive and not drive.terminal:
                    raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
                if name in self._robots:
                    sample = self.observe(name)
                    if sample.speed_m_s > 0.02 or abs(sample.yaw_rate_rad_s) > 0.05:
                        raise PhysicsError("ROBOT_BUSY", "STATIONARY_BASE_REQUIRED")
        status = controller.submit(command, self.tick)
        if new_command:
            carrier = controller.carriers.handoff_carrier(command)
            if carrier is not None:
                controller.carriers.claimed.add(carrier)
        return status

    def manipulation_observation(
        self, robot_name: str, part_name: str, grasp_name: str, destination_name: str = ""
    ):
        """Measured grasp/support state; never inferred from attachment bookkeeping."""
        from .manipulation_observations import observe

        self._require_healthy()
        return observe(
            self._mechanisms_required(), robot_name, part_name, grasp_name, destination_name
        )

    def cooperative_manipulation_observation(
        self, robot_names, part_name, grasp_names, destination_name=""
    ):
        """Measured paired grasp/load state; one lost peer invalidates both bindings."""
        from .manipulation_observations import observe_cooperative

        self._require_healthy()
        return observe_cooperative(
            self._mechanisms_required(), robot_names, part_name, grasp_names, destination_name
        )

    def mate_observation(self, mate_name: str):
        """Ideal local connector measurements; visibility/authority belongs to the owner."""
        self._require_healthy()
        return self._mechanisms_required().assembly.observe(mate_name)

    def assembly_mate_readings(self, mate_name: str):
        """Public measured CAD connector values; never a canonical Outcome."""
        from .manipulation_observations import observe_mate

        self._require_healthy()
        return observe_mate(self._mechanisms_required(), mate_name)

    def construction_inspection_reading(self, assembly_name: str):
        """Fresh named I1 rays and physical readings; no final-goal verdict."""
        from .inspection_observation import observe_inspection

        self._require_healthy()
        return observe_inspection(self, assembly_name)

    def mechanism_status(self, execution_id: str) -> CommandStatus | CooperativeStatus:
        return self._mechanisms_required().status(execution_id)

    def cancel_mechanism(self, execution_id: str) -> CommandStatus | CooperativeStatus:
        self._require_healthy()
        controller = self._mechanisms_required()
        controller.status(execution_id)
        command = controller.executions[execution_id].command
        names = command.robot_names if hasattr(command, "robot_names") else (command.robot_name,)
        for name in names:
            self._transport_exclusion(name, "")
        return controller.cancel(execution_id, self.tick)

    def mechanism_observation(self, robot_name: str) -> MechanismObservation:
        """Copy declared joint/tool measurements, including retained fault custody."""
        controller = self._mechanisms_required()
        if robot_name not in controller.robots:
            raise PhysicsError("UNKNOWN_ROBOT", "MECHANISM_MAPPING_REQUIRED")
        return controller.observe(robot_name)

    def _mechanisms_required(self):
        if self._manipulation is None:
            raise PhysicsError("INVALID_MECHANISM", "MECHANISMS_DISABLED")
        return self._manipulation

    def submit(self, command: MotionCommand) -> CommandStatus:
        if (
            not isinstance(command, MotionCommand)
            or not isinstance(command.execution_id, str)
            or not 1 <= len(command.execution_id) <= 128
        ):
            raise PhysicsError("INVALID_COMMAND", "EXECUTION_ID_REQUIRED")
        if self._manipulation is not None and command.execution_id in self._manipulation.executions:
            raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        if self._charging is not None:
            if command.execution_id in self._charging.commands:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
        previous = self._commands.get(command.execution_id)
        if previous is not None:
            if previous.command != command:
                raise PhysicsError("IDEMPOTENCY_CONFLICT", "EXECUTION_PAYLOAD_CHANGED")
            return previous.status()
        self._transport_exclusion(command.robot_name, command.execution_id)
        self._service_exclusion(command.robot_name, command.execution_id)
        self._require_healthy()
        if self._manipulation is not None:
            self._manipulation.carriers.exclusion(command.robot_name)
        if self._charging is not None and command.robot_name in self._charging.active:
            raise PhysicsError("ROBOT_BUSY", "DOCK_EXECUTION_ACTIVE")
        if command.robot_name not in self._robots:
            raise PhysicsError("UNKNOWN_ROBOT", "PROFILE_MAPPING_REQUIRED")
        if self._robots[command.robot_name].parked_replacement:
            raise PhysicsError("PARKED_REPLACEMENT", "REJOIN_NOT_IMPLEMENTED")
        if command.kind not in {"navigate", "park", "hold"}:
            raise PhysicsError("INVALID_COMMAND", "UNKNOWN_SKILL")
        if (command.kind == "hold" and command.zone_name is not None) or (
            command.kind != "hold" and command.zone_name not in self._zones
        ):
            raise PhysicsError("INVALID_COMMAND", "NAMED_ZONE_REQUIRED")
        if (
            type(command.max_duration_ticks) is not int
            or not 1 <= command.max_duration_ticks <= self.profile.max_command_ticks
        ):
            raise PhysicsError("INVALID_COMMAND", "DURATION_OUT_OF_BOUNDS")
        if (
            type(command.max_speed_m_s) not in {float, int}
            or not math.isfinite(command.max_speed_m_s)
            or not 0 <= command.max_speed_m_s <= self.profile.max_speed_m_s
            or (command.kind != "hold" and command.max_speed_m_s == 0)
        ):
            raise PhysicsError("INVALID_COMMAND", "SPEED_OUT_OF_BOUNDS")
        if self._manipulation is not None and (
            command.robot_name in self._manipulation.active
            or command.robot_name in self._manipulation.attachments
        ):
            raise PhysicsError("ROBOT_BUSY", "MECHANISM_EXECUTION_OR_CUSTODY_ACTIVE")
        active = self._active.get(command.robot_name)
        if active and not active.terminal:
            raise PhysicsError("ROBOT_BUSY", "EXECUTION_STILL_ACTIVE")
        controller = DriveController(command, self.tick)
        self._commands[command.execution_id] = controller
        self._active[command.robot_name] = controller
        return controller.status()

    def command_status(self, execution_id: str) -> CommandStatus:
        return self._execution(execution_id).status()

    def cancel(self, execution_id: str) -> CommandStatus:
        return self._execution(execution_id).cancel(self.tick)

    def _execution(self, execution_id: str) -> DriveController:
        if execution_id not in self._commands:
            raise PhysicsError("UNKNOWN_EXECUTION", "EXECUTION_NOT_ACCEPTED")
        return self._commands[execution_id]

    def _sensor(self, name: str) -> tuple[float, ...]:
        sensor = self._model.sensor(name)
        return tuple(
            float(v) for v in self._data.sensordata[sensor.adr[0] : sensor.adr[0] + sensor.dim[0]]
        )

    @staticmethod
    def _pose(position, quaternion) -> Pose:
        w, x, y, z = quaternion
        return Pose(*map(float, position), (float(x), float(y), float(z), float(w)))

    def expected_mounted_pack(self, robot_name: str) -> str | None:
        """Current installed identity; service-isolated robots have no powered mount."""
        self._require_healthy()
        if robot_name not in self._robots:
            raise PhysicsError("UNKNOWN_ROBOT", "PROFILE_MAPPING_REQUIRED")
        if self._battery_layout is None or self._energy is None:
            return None
        service = self._energy.service_snapshot()
        if robot_name in service["isolated"]:
            return None
        return service["installed"].get(robot_name)

    def _mounted_pack(self, robot_name):
        from .batteries import mounted_pack_binding

        pack = self.expected_mounted_pack(robot_name)
        if pack is None:
            return None
        current = next(p for p in self._energy.snapshot().packs if p.pack_id == pack)
        if current.custody != robot_name:
            return None
        return mounted_pack_binding(self._model, self._data, robot_name, pack)

    def mounted_pack_bodies(self, robot_name: str) -> tuple[int, ...]:
        """Native ownership for the exact currently connected pack only."""
        binding = self._mounted_pack(robot_name)
        return () if binding is None else (binding[0],)

    def mounted_pack_contacts(self, robot_name: str) -> tuple[tuple[int, int], ...]:
        """Only the qualified bracket/casing pair is an internal support contact."""
        binding = self._mounted_pack(robot_name)
        return () if binding is None else (binding[1],)

    def _motion_execution_id(self, robot_name: str) -> str | None:
        # Terminal transport remains the source of its settling observations.
        # Only a newer admission supersedes it; retries and later status changes
        # do not change acceptance order or reclaim observation correlation.
        motion = self._active.get(robot_name)
        if self._transport is not None:
            for transport in self._transport.commands.values():
                if robot_name in transport.command.robot_names and (
                    motion is None or transport.accepted_tick > motion.accepted_tick
                ):
                    motion = transport
        return motion.command.execution_id if motion is not None else None

    def observe(self, robot_name: str) -> RobotSample:
        self._require_healthy()
        if robot_name not in self._robots:
            raise PhysicsError("UNKNOWN_ROBOT", "PROFILE_MAPPING_REQUIRED")
        body_id = self._body_ids[robot_name]
        pose = self._pose(
            self._sensor(f"{robot_name}.position"), self._sensor(f"{robot_name}.quaternion")
        )
        if self._proximity_self_filter and not all(
            math.isfinite(value) for value in (pose.x_m, pose.y_m, pose.z_m, *pose.quaternion_xyzw)
        ):
            self._fail_closed("NONFINITE_RAY_GEOMETRY")
        origin = np.array((pose.x_m, pose.y_m, pose.z_m + 0.03))
        ranges = []
        for label, offset in (("front-left", 0.3), ("front", 0.0), ("front-right", -0.3)):
            heading = pose.yaw_rad + offset
            maximum = self.profile.proximity_max_range_m
            direction = np.array((math.cos(heading), math.sin(heading), 0.0))
            if self._proximity_self_filter:
                try:
                    distance = external_ray(
                        self._model, self._data, origin, direction, body_id, maximum
                    )
                except PhysicsError as error:
                    self._fail_closed(error.reason)
            else:
                distance = mujoco.mj_ray(
                    self._model, self._data, origin, direction, None, True, body_id, None
                )
            ranges.append(
                ProximityReading(
                    f"{robot_name}.proximity.{label}",
                    min(maximum, distance) if distance >= 0 else maximum,
                    maximum,
                )
            )
        contact_count = non_support = 0
        internal_pack_contacts = self.mounted_pack_contacts(robot_name)
        normal_force = 0.0
        contacts = self._data.contact
        roots = self._model.body_rootid[self._model.geom_bodyid[contacts.geom]]
        for native_index in np.flatnonzero(np.any(roots == body_id, axis=1)):
            index = int(native_index)
            contact = contacts[index]
            contact_count += 1
            non_support += int(
                self._floor_id not in contact.geom
                and tuple(sorted(map(int, contact.geom))) not in internal_pack_contacts
            )
            force = np.zeros(6)
            mujoco.mj_contactForce(self._model, self._data, index, force)
            normal_force += abs(float(force[0]))
        velocity = self._sensor(f"{robot_name}.velocity")
        return RobotSample(
            robot_name,
            self._motion_execution_id(robot_name),
            self.run_id,
            self.epoch,
            self.tick,
            pose,
            math.sqrt(sum(v * v for v in velocity)),
            self._sensor(f"{robot_name}.angular-velocity")[2],
            tuple(ranges),
            contact_count,
            non_support,
            normal_force,
            tuple(
                self._sensor(f"{robot_name}.wheel.{side}.position")[0] for side in ("left", "right")
            ),
            tuple(
                self._sensor(f"{robot_name}.wheel.{side}.velocity")[0] for side in ("left", "right")
            ),
            tuple(float(self._data.actuator_force[i]) for i in self._actuators[robot_name]),
            self.profile.sha256,
            self.sensor_profile_id,
        )

    def step(self, ticks: int = 1) -> WorldFrame:
        self.advance(ticks)
        return self.snapshot()

    def advance(self, ticks: int = 1) -> None:
        """Advance physics without constructing a discarded observation frame.

        Controllers still sample their own sensors at the unchanged control cadence.
        """
        self._require_healthy()
        if type(ticks) is not int or not 1 <= ticks <= self.profile.max_command_ticks:
            raise PhysicsError("INVALID_STEP", "TICKS_OUT_OF_BOUNDS")
        if self._energy is not None and self.tick == 0:
            if any(
                pack.energy_wh == 0 and pack.custody in self._robots
                for pack in self._energy.snapshot().packs
            ):
                self._fail_closed("ENERGY_DEPLETED")
        for _ in range(ticks):
            for controller in self._active.values():
                if self.tick >= controller.accepted_tick + controller.command.max_duration_ticks:
                    controller.request_stop(self.tick, "DEADLINE_EXCEEDED")
                if (
                    controller.phase == "STOP_REQUESTED"
                    and self.tick - controller.updated_tick >= self.profile.max_stop_ticks
                ):
                    self._fail_closed("STOP_TIMEOUT")
            for name, controller in self._active.items():
                if (
                    not controller.terminal
                    and self.expected_mounted_pack(name) is not None
                    and not self.mounted_pack_bodies(name)
                ):
                    controller.transition("UNKNOWN", self.tick, "MOUNTED_PACK_LOST")
                    self._data.ctrl[list(self._actuators[name])] = 0
            if self.tick % self.profile.control_every_ticks == 0:
                for name, controller in self._active.items():
                    zone = self._zones.get(controller.command.zone_name)
                    controls = controller.update(self.observe(name), zone, self.profile, self.tick)
                    self._data.ctrl[list(self._actuators[name])] = controls
            connections = () if self._charging is None else self._charging.update()
            # Only construction uses cached dynamics. The model remains implicitfast;
            # World changes controls, never native positions/velocities. An external
            # callback can change other inputs, so retain the full pipeline in that case.
            reuse_forward = self._construction is not None and not any(
                callback() is not None
                for callback in (
                    mujoco.get_mjcb_control,
                    mujoco.get_mjcb_passive,
                    mujoco.get_mjcb_sensor,
                    mujoco.get_mjcb_contactfilter,
                    mujoco.get_mjcb_act_dyn,
                    mujoco.get_mjcb_act_gain,
                    mujoco.get_mjcb_act_bias,
                )
            )
            try:
                if self._battery_service is not None:
                    try:
                        self._battery_service.before_control()
                    except PhysicsError as error:
                        self._battery_service.fail_closed(f"{error.code}.{error.reason}")
                if self._module_service is not None:
                    try:
                        self._module_service.before_control(self.tick)
                    except PhysicsError as error:
                        self._module_service.fail_closed(str(error))
                if self._manipulation is not None:
                    try:
                        self._manipulation.update(
                            self.tick,
                            service_goals=None
                            if self._module_service is None
                            else self._module_service.goals,
                        )
                    except PhysicsError as error:
                        self._fail_closed(f"MECHANISM_{error.reason}")
                if self._battery_service is not None:
                    try:
                        self._battery_service.after_control()
                    except PhysicsError as error:
                        self._battery_service.fail_closed(f"{error.code}.{error.reason}")
                if self._transport is not None:
                    self._transport.update()
                if (
                    reuse_forward
                    and self._forward_controls is not None
                    and self._forward_state == self._forward_inputs()
                ):
                    mujoco.mj_checkPos(self._model, self._data)
                    mujoco.mj_checkVel(self._model, self._data)
                    if self._data.ctrl.tobytes() == self._forward_controls:
                        mujoco.mj_checkAcc(self._model, self._data)
                        mujoco.mj_implicit(self._model, self._data)
                    else:
                        # Current position/velocity stages are still valid; changed
                        # controls require fresh actuation, constraints and acceleration.
                        mujoco.mj_step2(self._model, self._data)
                else:
                    mujoco.mj_step(self._model, self._data)
                self.tick += 1
                self._check_native_state()
                sample = None
                if self._energy is not None:
                    try:
                        sample = self._energy.sample_step(self._data, end_tick=self.tick)
                    except PhysicsError as error:
                        self._fail_closed(f"ENERGY_ACCOUNTING_{error.reason}")
                if self._wear is not None:
                    try:
                        self._wear.advance(self._data, end_tick=self.tick)
                    except PhysicsError as error:
                        self._fail_closed(f"WEAR_{error.reason}")
                # Recompute actuation after force-limit mutation before caching dynamics.
                mujoco.mj_forward(self._model, self._data)
                self._check_native_state()
                if self._charging is not None:
                    connections = self._charging.end_connections()
                if self._energy is not None:
                    try:
                        result = self._energy.advance(
                            self._data, end_tick=self.tick, connections=connections, sample=sample
                        )
                    except PhysicsError as error:
                        self._fail_closed(f"ENERGY_ACCOUNTING_{error.reason}")
                    if result.depleted_robots:
                        self._fail_closed("ENERGY_DEPLETED")
                if self._module_service is not None:
                    self._module_service.tick = self.tick
                if self._battery_service is not None:
                    self._battery_service.tick = self.tick
                self._forward_controls = self._data.ctrl.tobytes() if reuse_forward else None
                self._forward_state = self._forward_inputs() if reuse_forward else None
            except PhysicsError:
                raise
            except Exception:
                self._fail_closed("NATIVE_EXCEPTION")

    def _forward_inputs(self) -> tuple[bytes, ...]:
        # Controls alone can reuse position/velocity stages. Any constraint,
        # configuration, velocity, activation or applied-force change cannot.
        # Capture after all controller hooks, including service latch changes.
        return tuple(
            array.tobytes()
            for array in (
                self._data.eq_active,
                self._model.actuator_forcerange,
                self._data.qpos,
                self._data.qvel,
                self._data.act,
                self._data.qfrc_applied,
                self._data.xfrc_applied,
            )
        )

    def _require_healthy(self) -> None:
        if self._fault_reason is not None:
            raise PhysicsError("PHYSICS_FAULT", self._fault_reason)

    def _fail_closed(self, reason: str) -> None:
        self._fault_reason = reason
        self._forward_controls = None
        self._data.ctrl[:] = 0.0
        for controller in self._active.values():
            if not controller.terminal:
                controller.transition("UNKNOWN", self.tick, reason)
        if self._transport is not None:
            self._transport.fail_closed(reason)
        if self._charging is not None:
            self._charging.fail_closed(reason)
        if self._manipulation is not None:
            self._manipulation.fail_closed(self.tick, reason)
        raise PhysicsError("PHYSICS_FAULT", reason)

    def _check_native_state(self) -> None:
        for array in (
            self._data.qpos,
            self._data.qvel,
            self._data.qacc,
            self._data.ctrl,
            self._data.sensordata,
            self._data.actuator_force,
        ):
            if not np.isfinite(array).all():
                self._fail_closed("NONFINITE_NATIVE_STATE")
        if any(warning.number for warning in self._data.warning):
            self._fail_closed("NATIVE_WARNING")
        if not math.isclose(self.sim_time_s, self.tick * self.profile.dt, rel_tol=0, abs_tol=1e-7):
            self._fail_closed("SIM_CLOCK_DIVERGED")
        if np.any(
            np.abs(self._data.ctrl[self._wheel_actuator_ids])
            > self.profile.max_wheel_speed_rad_s + 1e-8
        ) or np.any(
            np.abs(self._data.actuator_force[self._wheel_actuator_ids])
            > self.profile.max_motor_torque_nm + 1e-8
        ):
            self._fail_closed("ACTUATOR_BOUND_EXCEEDED")
        if self._manipulation is not None:
            for robot, ids in self._manipulation.actuators.items():
                limits = self._manipulation.axis_limits[robot][4]
                if np.any(np.abs(self._data.ctrl[ids]) > limits + 1e-8) or np.any(
                    np.abs(self._data.actuator_force[ids]) > limits + 1e-8
                ):
                    self._fail_closed("MECHANISM_ACTUATOR_BOUND_EXCEEDED")
        for qpos, dof in zip(self._free_qpos, self._free_dof):
            velocity = self._data.qvel[dof : dof + 6]
            if (
                np.linalg.norm(velocity[:3]) > self.profile.max_measured_speed_m_s
                or np.linalg.norm(velocity[3:]) > self.profile.max_measured_angular_speed_rad_s
            ):
                self._fail_closed("MOTION_ENVELOPE_EXCEEDED")
            position = self._data.qpos[qpos : qpos + 3]
            if (
                any(abs(v) >= bound for v, bound in zip(position[:2], self.profile.pad_half_size_m))
                or not 0.05 <= position[2] <= 0.5
            ):
                self._fail_closed("BASE_OUTSIDE_PAD_ENVELOPE")

    def presentation_poses(self) -> tuple[BodyPose, ...]:
        """Copy current body poses without sampling robot sensors."""
        self._require_healthy()
        return tuple(
            BodyPose(self._model.body(i).name, self._pose(self._data.xpos[i], self._data.xquat[i]))
            for i in range(1, self._model.nbody)
        )

    def snapshot(self) -> WorldFrame:
        poses = self.presentation_poses()
        return WorldFrame(
            self.run_id,
            self.epoch,
            self.tick,
            self.profile.dt_numerator,
            self.profile.dt_denominator,
            tuple(self.observe(name) for name in self._robots),
            poses,
            tuple(controller.status() for controller in self._commands.values()),
        )

    def evaluator_snapshot(self) -> EvaluatorSnapshot:
        """Copy native evidence, including after fault; trusted evaluator only."""
        bodies = tuple(
            BodyDynamics(
                self._model.body(i).name,
                float(self._model.body_mass[i]),
                self._pose(self._model.body_ipos[i], self._model.body_iquat[i]),
                tuple(map(float, self._model.body_inertia[i])),
            )
            for i in range(1, self._model.nbody)
        )
        contacts = []
        for index in range(self._data.ncon):
            native = self._data.contact[index]
            force = np.zeros(6)
            mujoco.mj_contactForce(self._model, self._data, index, force)
            contacts.append(
                Contact(
                    tuple(self._model.geom(g).name for g in native.geom),
                    float(native.dist),
                    tuple(map(float, native.pos)),
                    abs(float(force[0])),
                )
            )
        return EvaluatorSnapshot(
            self.run_id,
            self.epoch,
            self.tick,
            mujoco.__version__,
            self.profile.sha256,
            self.model_sha256,
            tuple(map(float, self._data.qpos)),
            tuple(map(float, self._data.qvel)),
            tuple(map(float, self._data.qacc)),
            tuple(map(float, self._data.ctrl[self._wheel_actuator_ids])),
            tuple(map(float, self._data.actuator_force[self._wheel_actuator_ids])),
            bodies,
            tuple(contacts),
            self._fault_reason,
        )

    def checkpoint_state(self) -> NativeCheckpoint:
        """Read-only owner-thread export; no runtime import or restore is provided."""
        self._require_healthy()
        specification = int(mujoco.mjtState.mjSTATE_INTEGRATION)
        state = np.empty(mujoco.mj_stateSize(self._model, specification), dtype=np.float64)
        mujoco.mj_getState(self._model, self._data, state, specification)
        if not np.isfinite(state).all():
            raise PhysicsError("PHYSICS_FAULT", "NONFINITE_CHECKPOINT_STATE")
        model = np.empty(mujoco.mj_sizeModel(self._model), dtype=np.uint8)
        mujoco.mj_saveModel(self._model, buffer=model)
        metadata = {
            "audience": "PRIVATE_NATIVE_CHECKPOINT",
            "run_id": self.run_id,
            "epoch": self.epoch,
            "tick": self.tick,
            "engine": "mujoco",
            "engine_version": mujoco.__version__,
            "profile_sha256": self.profile.sha256,
            "profile": asdict(self.profile),
            "model_sha256": self.model_sha256,
            "compiled_mjcf": self.mjcf,
            "static_scene_sha256": self.static_scene_sha256,
            "dt_numerator": self.profile.dt_numerator,
            "dt_denominator": self.profile.dt_denominator,
            "controllers": [asdict(self._commands[key]) for key in sorted(self._commands)],
            "active_executions": {
                name: control.command.execution_id for name, control in sorted(self._active.items())
            },
            "fault_reason": self._fault_reason,
            "sensor_profile_id": self.sensor_profile_id,
            "rng": "NOT_USED_BY_THIS_DETERMINISTIC_BASE_PROFILE",
            "plugins": [],
            "external_callbacks": [],
        }
        if self._module_service is not None:
            metadata["module_service"] = {
                "reading": self._module_service.reading(),
                "command": None
                if self._module_service.command is None
                else asdict(self._module_service.command),
                "source_sha256": hashlib.sha256(
                    (
                        Path(__file__).parent.parent / "controllers" / "module_service.py"
                    ).read_bytes()
                ).hexdigest(),
                "layout_sha256": hashlib.sha256(
                    Path(__file__).with_name("module_layout.py").read_bytes()
                ).hexdigest(),
                "restore": "UNSUPPORTED",
            }
        if self._transport is not None:
            metadata["loaded_transport"] = self._transport.checkpoint_state()
        if self._construction is not None:
            metadata["construction_sha256"] = self._construction.sha256
            metadata["construction_stock_sha256"] = self._construction.stock_sha256
            metadata["construction_source_sha256"] = self._construction.source_sha256
        if self._manipulation is not None:
            metadata["mechanisms"] = self._manipulation.checkpoint_state()
        if self._charging is not None:
            metadata["charging"] = {
                "layout": asdict(self._charging_layout),
                "layout_sha256": self._charging_layout.sha256,
                "source_sha256": {
                    name: hashlib.sha256(path.read_bytes()).hexdigest()
                    for name, path in (
                        ("chargers.py", Path(__file__).with_name("chargers.py")),
                        ("docking.py", Path(__file__).parent.parent / "controllers" / "docking.py"),
                    )
                },
                "commands": [asdict(c) for c in self._charging.commands.values()],
                "statuses": [asdict(v) for v in self._charging.statuses.values()],
            }
        if self._wear is not None:
            metadata["wear"] = {
                "state": self._wear.checkpoint_state(),
                "source_sha256": self._wear_source_sha256,
                "model_mjb_sha256": hashlib.sha256(model.tobytes()).hexdigest(),
            }
        if self._battery_layout is not None:
            metadata["battery_layout_sha256"] = self._battery_layout.sha256
            if self._battery_service is not None:
                metadata["battery_service"] = self._battery_service.checkpoint_state()
        if self._energy is not None:
            metadata["energy"] = {
                "profile": asdict(self._energy_profile),
                "state": asdict(self._energy.snapshot()),
                "source_sha256": self._energy_source_sha256,
            }
        return NativeCheckpoint(
            model.tobytes(),
            state.astype("<f8").tobytes(),
            specification,
            len(state),
            json.dumps(metadata, sort_keys=True, separators=(",", ":"), allow_nan=False).encode(),
        )

    def visual_geometry(self) -> tuple[VisualGeometry, ...]:
        """Read-only compiled primitives, in each streamed body's local frame.

        MuJoCo boxes use half extents; spheres use radius at size[0]; cylinders
        use radius and half length at size[0:2], with intrinsic axis +Z.
        CAD meshes are returned separately by visual_meshes(), never as boxes.
        """
        return tuple(
            VisualGeometry(
                self._model.geom(i).name,
                self._model.body(int(self._model.geom_bodyid[i])).name,
                mujoco.mjtGeom(int(self._model.geom_type[i])).name.removeprefix("mjGEOM_").lower(),
                tuple(map(float, self._model.geom_size[i])),
                self._pose(self._model.geom_pos[i], self._model.geom_quat[i]),
                tuple(map(float, self._model.geom_rgba[i])),
            )
            for i in range(self._model.ngeom)
            if self._model.geom_type[i] != mujoco.mjtGeom.mjGEOM_MESH
        )

    def visual_meshes(self) -> tuple[VisualMesh, ...]:
        """Copy visible native mesh vertices and local transforms, excluding colliders."""
        result = []
        for i in range(self._model.ngeom):
            if (
                self._model.geom_type[i] != mujoco.mjtGeom.mjGEOM_MESH
                or self._model.geom_rgba[i][3] == 0
            ):
                continue
            mesh_id = int(self._model.geom_dataid[i])
            start = int(self._model.mesh_vertadr[mesh_id])
            end = start + int(self._model.mesh_vertnum[mesh_id])
            face = int(self._model.mesh_faceadr[mesh_id])
            face_end = face + int(self._model.mesh_facenum[mesh_id])
            result.append(
                VisualMesh(
                    self._model.geom(i).name,
                    self._model.body(int(self._model.geom_bodyid[i])).name,
                    tuple(tuple(map(float, point)) for point in self._model.mesh_vert[start:end]),
                    tuple(tuple(map(int, tri)) for tri in self._model.mesh_face[face:face_end]),
                    self._pose(self._model.geom_pos[i], self._model.geom_quat[i]),
                    tuple(map(float, self._model.geom_rgba[i])),
                )
            )
        return tuple(result)
