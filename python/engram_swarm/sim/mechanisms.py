"""Trusted construction of finite-force physical lifts and Cartesian manipulators.

Call compose once, before compiling the one native World. Geometry is original,
SI and Z-up; no runtime state setters or canonical custody authority live here.
"""

from __future__ import annotations

from dataclasses import dataclass
import hashlib
import math
from typing import TYPE_CHECKING
import xml.etree.ElementTree as ET

from tools.swarm import import_assets as assets

from .profiles import PhysicsError

GRASP_CONNECTOR_V2 = {
    "schema_version": "engram.swarm-demo/grasp-connector.v2",
    "solref": [0.01, 1.0],
    "solimp": [0.9999, 0.9999, 0.001, 0.5, 2.0],
    "torquescale_m": 0.5,
}

GRASP_CONNECTOR_V3 = {
    **GRASP_CONNECTOR_V2,
    "schema_version": "engram.swarm-demo/grasp-connector.v3",
    "tool_contact_preload_m": 0.0002,
}

if TYPE_CHECKING:
    from .construction import Construction
    from engram_swarm.cad.types import Part, Mate


def require(condition, reason):
    if not condition:
        raise PhysicsError("INVALID_MECHANISM", reason)


def numbers(values):
    return " ".join(format(float(v), ".17g") for v in values)


@dataclass(frozen=True)
class Axis:
    name: str
    kind: str
    lower: float
    upper: float
    speed: float
    acceleration: float
    force: float
    kp: float
    kd: float


@dataclass(frozen=True)
class RobotMechanism:
    name: str
    kind: str
    payload_kg: float
    parked: bool
    axes: tuple[Axis, ...]
    tool_site: str | None
    tool_geom: str | None


@dataclass(frozen=True)
class MechanismBindings:
    profile_sha256: str
    robots: tuple[RobotMechanism, ...]
    parts: tuple[Part, ...]
    body_names: tuple[str, ...]
    dt_s: float
    position_tolerance_m: float
    orientation_tolerance_rad: float
    relative_speed_m_s: float
    contact_force_min_n: float
    stable_release_ticks: int
    lift_clearance_m: float
    mates: tuple[Mate, ...] = ()
    cooperative_lift_clearance_m: float = 0.2


@dataclass(frozen=True)
class Mechanisms:
    raw: bytes
    sha256: str

    @property
    def configuration(self):
        # Return a new parsed value: retained profile bytes cannot be changed
        # through a caller-owned dictionary after hash validation.
        return assets.strict_json(self.raw)

    @classmethod
    def load(cls, raw: bytes, *, expected_sha256: str) -> "Mechanisms":
        require(isinstance(raw, bytes) and len(raw) <= 16384, "PROFILE_SIZE")
        require(hashlib.sha256(raw).hexdigest() == expected_sha256, "PROFILE_DIGEST_MISMATCH")
        try:
            value = assets.strict_json(raw)
            require(
                isinstance(value, dict)
                and set(value)
                == {
                    "schema_version",
                    "geometry_revision",
                    "classification",
                    "dt_s",
                    "position_tolerance_m",
                    "orientation_tolerance_rad",
                    "relative_speed_m_s",
                    "contact_force_min_n",
                    "stable_release_ticks",
                    "lift_clearance_m",
                    "robots",
                    "lift",
                    "arm",
                    "sensor_model",
                    "mechanical_abstraction",
                }
                | (
                    {"grasp_connector"}
                    if isinstance(value, dict)
                    and value.get("schema_version")
                    in {
                        "engram.swarm-demo/actuated-mechanisms.v2",
                        "engram.swarm-demo/actuated-mechanisms.v3",
                        "engram.swarm-demo/actuated-mechanisms.v4",
                    }
                    else set()
                )
                | (
                    {"cooperative_lift_clearance_m"}
                    if isinstance(value, dict)
                    and value.get("schema_version") == "engram.swarm-demo/actuated-mechanisms.v4"
                    else set()
                ),
                "PROFILE_FIELDS",
            )
            require(
                value["schema_version"]
                in {
                    "engram.swarm-demo/actuated-mechanisms.v1",
                    "engram.swarm-demo/actuated-mechanisms.v2",
                    "engram.swarm-demo/actuated-mechanisms.v3",
                    "engram.swarm-demo/actuated-mechanisms.v4",
                },
                "VERSION",
            )
            if value["schema_version"] == "engram.swarm-demo/actuated-mechanisms.v2":
                require(value["grasp_connector"] == GRASP_CONNECTOR_V2, "GRASP_CONNECTOR_PROFILE")
            v3 = value["schema_version"] in {
                "engram.swarm-demo/actuated-mechanisms.v3",
                "engram.swarm-demo/actuated-mechanisms.v4",
            }
            if value["schema_version"] == "engram.swarm-demo/actuated-mechanisms.v4":
                require(
                    value["cooperative_lift_clearance_m"] == 1.2, "COOPERATIVE_CLEARANCE_PROFILE"
                )
            if v3:
                require(value["grasp_connector"] == GRASP_CONNECTOR_V3, "GRASP_CONNECTOR_PROFILE")
            require(
                type(value["geometry_revision"]) is int
                and value["geometry_revision"] == (3 if v3 else 2),
                "GEOMETRY_REVISION",
            )
            require(value["dt_s"] == 0.002 and value["stable_release_ticks"] == 1000, "CLOCK")
            require(
                value["position_tolerance_m"] == 0.02
                and abs(value["orientation_tolerance_rad"] - math.pi / 60) < 1e-12
                and value["relative_speed_m_s"] == 0.02
                and value["contact_force_min_n"] == 0.05
                and value["lift_clearance_m"] == 0.2,
                "CONTACT_PROFILE",
            )
            required = (
                ("C1", "fork_lift", 30, False),
                ("C2", "fork_lift", 30, False),
                ("C3", "fork_lift", 30, True),
                ("A1", "cartesian_arm", 10, False),
                ("L1", "cartesian_arm", 10, False),
                ("S1", "cartesian_arm", 5, False),
            )
            require(
                tuple((r["name"], r["kind"], r["payload_kg"], r["parked"]) for r in value["robots"])
                == required,
                "ROBOT_CAPABILITIES",
            )
            require(
                all(
                    set(r) == {"name", "kind", "payload_kg", "parked"} and type(r["parked"]) is bool
                    for r in value["robots"]
                ),
                "ROBOT_FIELDS",
            )
            require(
                set(value["lift"])
                == {"range_m", "velocity_m_s", "acceleration_m_s2", "force_n", "kp", "kd"}
                and set(value["arm"])
                == {
                    "x_range_m",
                    "y_range_m",
                    "z_range_m",
                    "angle_range_rad",
                    "velocity_m_s",
                    "velocity_rad_s",
                    "acceleration_m_s2",
                    "acceleration_rad_s2",
                    "xy_force_n",
                    "z_force_n",
                    "wrist_torque_nm",
                    "linear_kp",
                    "linear_kd",
                    "angular_kp",
                    "angular_kd",
                },
                "AXIS_FIELDS",
            )
            for block in (value["lift"], value["arm"]):
                for k, item in block.items():
                    if isinstance(item, list):
                        require(
                            len(item) == 2
                            and all(type(v) in (float, int) and math.isfinite(v) for v in item)
                            and -math.pi <= item[0] < item[1] <= math.pi,
                            "JOINT_RANGE",
                        )
                    else:
                        require(
                            type(item) in (float, int) and math.isfinite(item) and 0 < item <= 6000,
                            "ACTUATOR_LIMIT",
                        )
            # The authored links and collision envelope qualify only these travels.
            for block, key, lower, upper in (
                ("lift", "range_m", 0, 1),
                ("arm", "x_range_m", 0, 0.65),
                ("arm", "y_range_m", -0.4, 0.4),
                ("arm", "z_range_m", -1.4, 0.9),
                ("arm", "angle_range_rad", -math.pi, math.pi),
            ):
                limits = value[block][key]
                require(lower <= limits[0] <= 0 <= limits[1] <= upper, "GEOMETRY_TRAVEL_LIMIT")
            require(
                value["lift"]["force_n"] <= 600
                and value["arm"]["z_force_n"] <= 300
                and value["arm"]["xy_force_n"] <= 150
                and value["arm"]["wrist_torque_nm"] <= 40,
                "FORCE_LIMIT",
            )
            require(
                value["lift"]["velocity_m_s"] <= 0.15
                and value["arm"]["velocity_m_s"] <= 0.15
                and value["arm"]["velocity_rad_s"] <= 0.5
                and value["lift"]["acceleration_m_s2"] <= 0.4
                and value["arm"]["acceleration_m_s2"] <= 0.4
                and value["arm"]["acceleration_rad_s2"] <= 1,
                "VELOCITY_OR_ACCELERATION_LIMIT",
            )
        except (KeyError, TypeError, assets.ImportFailure) as error:
            raise PhysicsError("INVALID_MECHANISM", "PROFILE_FIELDS") from error
        return cls(raw, expected_sha256)

    def compose(self, root: ET.Element, construction: Construction | None) -> MechanismBindings:
        """Append native mechanisms, retaining all existing body and asset identities."""
        world, motors, sensors = (root.find(n) for n in ("worldbody", "actuator", "sensor"))
        require(all(node is not None for node in (world, motors, sensors)), "WORLD_RECIPE_REQUIRED")
        require(float(root.find("option").get("timestep")) == self.configuration["dt_s"], "CLOCK")
        robots, bodies = [], []
        parts = () if construction is None else tuple(item.part for item in construction.parts)
        equality = root.find("equality")
        if equality is None:
            equality = ET.SubElement(root, "equality")
        for record in self.configuration["robots"]:
            name = record["name"]
            base = world.find(f"body[@name='{name}.base']")
            require(
                base is not None
                and base.find(f"body[@name='{name}.lift']") is None
                and base.find(f"body[@name='{name}.arm.x']") is None,
                "ROBOT_BODY_OR_DUPLICATE",
            )
            if record["kind"] == "fork_lift":
                axis = self.configuration["lift"]
                geom(base, f"{name}.mast", (0.03, 0.25, 0.5), (0.45, 0, 0.45), 4)
                body = ET.SubElement(base, "body", name=f"{name}.lift", pos=".6 0 -.14")
                bodies.append(f"{name}.lift")
                axes = (
                    Axis(
                        f"{name}.lift.z",
                        "slide",
                        *axis["range_m"],
                        axis["velocity_m_s"],
                        axis["acceleration_m_s2"],
                        axis["force_n"],
                        axis["kp"],
                        axis["kd"],
                    ),
                )
                joint(body, axes[0], "0 0 1", motors, sensors)
                for side in (-1, 1):
                    geom(body, f"{name}.fork.{side}", (0.28, 0.045, 0.02), (0.2, side * 0.18, 0), 2)
                load_frame = f"{name}.lift.load-frame"
                ET.SubElement(body, "site", name=load_frame, size=".001", rgba="0 0 0 0")
                ET.SubElement(sensors, "force", name=f"{name}.lift.load", site=load_frame)
                ET.SubElement(sensors, "torque", name=f"{name}.lift.moment", site=load_frame)
                site, tool = None, None
            else:
                axes, site, tool = self._arm(base, name, motors, sensors, bodies)
                for part in parts:
                    if (
                        part.mass_kg <= record["payload_kg"] and part.minimum_manipulators == 1
                    ) or (
                        name in {"A1", "L1"}
                        and part.minimum_manipulators == 2
                        and part.mass_kg <= 2 * record["payload_kg"]
                    ):
                        for i in range(len(part.grasp_frames)):
                            grasp = self.configuration.get("grasp_connector")
                            ET.SubElement(
                                equality,
                                "weld",
                                name=connector_name(name, part.part_name, i),
                                site1=site,
                                site2=f"part.{part.part_name}.grasp.{i}",
                                active="false",
                                solref=numbers(grasp["solref"]) if grasp else ".01 1",
                                solimp=numbers(grasp["solimp"]) if grasp else ".9 .95 .001 .5 2",
                                torquescale=str(grasp["torquescale_m"]) if grasp else ".1",
                            )
            robots.append(
                RobotMechanism(
                    name, record["kind"], record["payload_kg"], record["parked"], axes, site, tool
                )
            )
        v = self.configuration
        return MechanismBindings(
            self.sha256,
            tuple(robots),
            parts,
            tuple(bodies),
            v["dt_s"],
            v["position_tolerance_m"],
            v["orientation_tolerance_rad"],
            v["relative_speed_m_s"],
            v["contact_force_min_n"],
            v["stable_release_ticks"],
            v["lift_clearance_m"],
            construction.mates if construction else (),
            v.get("cooperative_lift_clearance_m", v["lift_clearance_m"]),
        )

    def _arm(self, base, name, motors, sensors, bodies):
        cfg = self.configuration["arm"]
        geom(base, f"{name}.arm.mast", (0.025, 0.18, 0.8), (0.1, 0, 0.95), 6.4)
        parent, axes = base, []
        positions = (
            (0.1, 0, 1.5),
            (0.45, 0, -0.07),
            (0.1, 0, -0.15),
            (0, 0, -0.1),
            (0, 0, -0.08),
            (0, 0, -0.08),
        )
        vectors = ("1 0 0", "0 1 0", "0 0 1", "1 0 0", "0 1 0", "0 0 1")
        for index, suffix in enumerate(("x", "y", "z", "roll", "pitch", "yaw")):
            linear = index < 3
            axis_name = f"{name}.arm.{suffix}"
            body = ET.SubElement(parent, "body", name=axis_name, pos=numbers(positions[index]))
            bodies.append(axis_name)
            axis = Axis(
                axis_name,
                "slide" if linear else "hinge",
                *(cfg[f"{suffix}_range_m"] if linear else cfg["angle_range_rad"]),
                cfg["velocity_m_s" if linear else "velocity_rad_s"],
                cfg["acceleration_m_s2" if linear else "acceleration_rad_s2"],
                cfg[
                    "z_force_n" if suffix == "z" else "xy_force_n" if linear else "wrist_torque_nm"
                ],
                cfg["linear_kp" if linear else "angular_kp"],
                cfg["linear_kd" if linear else "angular_kd"],
            )
            axes.append(axis)
            joint(body, axis, vectors[index], motors, sensors)
            if index == 0:
                geom(body, axis_name, (0.25, 0.025, 0.025), (0.225, 0, 0), 2)
            elif index == 1:
                geom(body, axis_name, (0.03, 0.4, 0.025), (0, 0, 0), 1.2)
            elif index == 2:
                geom(body, axis_name, (0.025, 0.025, 0.18), (0, 0, 0.15), 1)
            else:
                ET.SubElement(
                    body,
                    "geom",
                    name=axis_name,
                    type="sphere",
                    size=".025",
                    mass=".2",
                    rgba=".3 .35 .4 1",
                )
            parent = body
        tool = f"{name}.arm.tool"
        ET.SubElement(
            parent,
            "geom",
            name=tool,
            type="cylinder",
            size=".025 .015",
            pos=numbers(
                (
                    0,
                    0,
                    -0.04
                    - self.configuration.get("grasp_connector", {}).get(
                        "tool_contact_preload_m", 0
                    ),
                )
            ),
            mass=".5",
            friction=".8 .005 .0001",
            rgba=".12 .14 .16 1",
        )
        site = f"{name}.arm.connector"
        ET.SubElement(parent, "site", name=site, pos="0 0 -.055", size=".005", rgba="0 0 0 0")
        ET.SubElement(sensors, "force", name=f"{name}.arm.load", site=site)
        ET.SubElement(sensors, "torque", name=f"{name}.arm.moment", site=site)
        return tuple(axes), site, tool


def connector_name(robot, part, index):
    return f"lift-connector.{robot}.{part}.{index}"


def geom(body, name, half_size, position, mass):
    ET.SubElement(
        body,
        "geom",
        name=name,
        type="box",
        size=numbers(half_size),
        pos=numbers(position),
        mass=str(mass),
        rgba=".4 .45 .5 1",
    )


def joint(body, axis, vector, motors, sensors):
    ET.SubElement(
        body,
        "joint",
        name=axis.name,
        type=axis.kind,
        axis=vector,
        limited="true",
        range=numbers((axis.lower, axis.upper)),
        damping="2",
        armature=".02",
    )
    ET.SubElement(
        motors,
        "motor",
        name=axis.name,
        joint=axis.name,
        gear="1",
        ctrllimited="true",
        ctrlrange=numbers((-axis.force, axis.force)),
        forcelimited="true",
        forcerange=numbers((-axis.force, axis.force)),
    )
    ET.SubElement(sensors, "jointpos", name=f"{axis.name}.position", joint=axis.name)
    ET.SubElement(sensors, "jointvel", name=f"{axis.name}.velocity", joint=axis.name)
    ET.SubElement(sensors, "actuatorfrc", name=f"{axis.name}.effort", actuator=axis.name)
