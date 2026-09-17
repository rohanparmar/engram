"""Finite physical pack inventory for commissioned native service qualification.

This explicitly anchored workcell is not a navigation or mobile service-stand
implementation. Ten original 4 kg boxes and connector abstractions are composed
before native model compilation; none is spawned or teleported during exchange.
"""

from dataclasses import dataclass
import hashlib
from pathlib import Path
from types import SimpleNamespace
import xml.etree.ElementTree as ET
import mujoco

from engram_swarm.cad.types import Part, Pose
from engram_swarm.controllers.manipulation import SupportTarget
from .mechanisms import Mechanisms, numbers

ROSTER = ("C1", "C2", "C3", "A1", "L1", "S1", "I1")
DIMENSIONS = (0.24, 0.16, 0.12)
MASS_KG = 4.0


@dataclass(frozen=True)
class BatteryLayout:
    packs: tuple[str, ...]
    bays: tuple[str, ...]
    depleted_cradles: tuple[str, ...]
    destinations: tuple[SupportTarget, ...]


def pack_part(name):
    x, y, z = DIMENSIONS
    inertia = (
        MASS_KG * (y * y + z * z) / 12,
        MASS_KG * (x * x + z * z) / 12,
        MASS_KG * (x * x + y * y) / 12,
    )
    return Part(
        name,
        "service-inventory",
        "synthetic-4kg-pack",
        DIMENSIONS,
        x * y * z,
        MASS_KG / (x * y * z),
        MASS_KG,
        (0, 0, 0),
        tuple(tuple(inertia[i] if i == j else 0.0 for j in range(3)) for i in range(3)),
        "synthetic-uniform-box",
        Pose(),
        (),
        (Pose((0, 0, z / 2)),),
        1,
        (0.15, 0.35, 0.65, 1),
    )


def commissioned_cell():
    """Fixed disclosed geometry only; no runtime target-pose arguments."""
    from .world import World

    root = ET.fromstring(World("commissioned-battery-fixture").mjcf)
    world = root.find("worldbody")
    equality = ET.SubElement(root, "equality")
    # Precompile fixture positioning only. C1 is supported by a rigid test
    # stand; the other six bases retain dynamic joints and explicit stand welds.
    for index, robot in enumerate(ROSTER):
        position = (
            (0, 0, 0.22)
            if robot == "S1"
            else (1.7, -0.22, 0.22)
            if robot == "C1"
            else (5 + index * 3, 0, 0.22)
        )
        body = world.find(f"body[@name='{robot}.base']")
        body.set("pos", numbers(position))
        body.set("quat", "1 0 0 0")
        if robot == "C1":
            body.remove(body.find("freejoint"))
        else:
            ET.SubElement(
                equality, "weld", name=robot + ".commissioning-stand", body1=robot + ".base"
            )
    positions = {
        f"pack-{r}": (0.9, -0.22, 0.41) if r == "C1" else (5 + i * 3, 0.7, 0.41)
        for i, r in enumerate(ROSTER)
    }
    positions["pack-S1"] = (-0.65, 0, 0.41)
    positions.update(
        {
            "pack-spare-1": (0.9, 0.22, 0.41),
            "pack-spare-2": (26, 2, 0.41),
            "pack-spare-3": (27, 2, 0.41),
        }
    )
    destinations = []
    for pack, position in positions.items():
        support = "bay-" + pack[5:] if pack[5:] in ROSTER else "cradle-" + pack
        center = position[:2] + (0.175,)
        owner = world
        ET.SubElement(
            owner,
            "geom",
            name=support,
            type="box",
            size=".15 .11 .175",
            pos=numbers(center),
            rgba=".4 .4 .4 1",
        )
        body = ET.SubElement(world, "body", name="part." + pack, pos=numbers(position))
        ET.SubElement(body, "freejoint")
        ET.SubElement(
            body,
            "geom",
            name="pack-geom." + pack,
            type="box",
            size=".12 .08 .06",
            mass="4",
            friction=".8 .005 .0001",
        )
        ET.SubElement(body, "site", name="part." + pack + ".grasp.0", pos="0 0 .06", size=".002")
        ET.SubElement(body, "site", name="pack-connector." + pack, size=".002")
        if pack[5:] in ROSTER:
            ET.SubElement(
                owner, "site", name="bay-connector." + pack[5:], pos=numbers(position), size=".002"
            )
    for number, y in ((1, -0.22), (2, 0.22)):
        support = f"depleted-{number}"
        ET.SubElement(
            world,
            "geom",
            name=support,
            type="box",
            size=".15 .11 .175",
            pos=numbers((1.25, y, 0.175)),
        )
        destinations.append(SupportTarget(support, "pack-C1", Pose((1.25, y, 0.41)), support))
    destinations.append(
        SupportTarget("C1-replacement", "pack-spare-1", Pose(positions["pack-C1"]), "bay-C1")
    )
    for robot in ROSTER:
        for pack in positions:
            ET.SubElement(
                equality,
                "weld",
                name=f"bay-latch.{robot}.{pack}",
                site1="bay-connector." + robot,
                site2="pack-connector." + pack,
                active="true" if pack == "pack-" + robot else "false",
                solref=".01 1",
            )
    raw = (
        Path(__file__).resolve().parents[3] / "demo/swarm/robots/mechanisms-v1.json"
    ).read_bytes()
    mechanisms = Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())
    bindings = mechanisms.compose(
        root,
        SimpleNamespace(
            parts=tuple(SimpleNamespace(part=pack_part(p)) for p in positions), mates=()
        ),
    )
    model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
    data = mujoco.MjData(model)
    mujoco.mj_forward(model, data)
    return (
        model,
        data,
        bindings,
        BatteryLayout(tuple(positions), ROSTER, ("depleted-1", "depleted-2"), tuple(destinations)),
    )


def commissioned_energy_profile(model, layout):
    return _pack_energy_profile(tuple(model.actuator(i).name for i in range(model.nu)), layout)


def _pack_energy_profile(actuator_names, layout):
    from .energy import EnergyProfile, PackSpec, RobotPower

    packs = tuple(
        PackSpec(
            p,
            500,
            1,
            12 if p == "pack-C1" else 450 if "spare" in p else 300,
            p[5:] if p[5:] in layout.bays else "cradle-" + p,
            "synthetic-48V-pack",
            48,
        )
        for p in layout.packs
    )
    robots = tuple(
        RobotPower(
            r,
            "pack-" + r,
            tuple(name for name in actuator_names if name.startswith(r + ".")),
            0.8,
            20,
            5,
            0,
        )
        for r in layout.bays
    )
    return EnergyProfile("commissioned-pack-exchange-v1", packs, robots)


@dataclass(frozen=True)
class MobileBatteryLayout:
    """Versioned additive mobile pack geometry; no change to e105 mechanisms."""

    raw: bytes
    sha256: str

    @property
    def configuration(self):
        from tools.swarm.import_assets import strict_json

        return strict_json(self.raw)

    @classmethod
    def load(cls, raw, *, expected_sha256):
        from .profiles import PhysicsError
        import math

        if (
            not isinstance(raw, bytes)
            or len(raw) > 16384
            or hashlib.sha256(raw).hexdigest() != expected_sha256
        ):
            raise PhysicsError("INVALID_BATTERY_LAYOUT", "PROFILE_DIGEST")
        result = cls(raw, expected_sha256)
        c = result.configuration
        keys = {
            "schema_version",
            "classification",
            "mechanism_profile_sha256",
            "pack_dimensions_m",
            "pack_mass_kg",
            "bay_offset_m",
            "bay_bracket_mass_kg",
            "recipient_target_xyz_m",
            "service_worker_xy_m",
            "stand_half_size_m",
            "stand_position_m",
            "pack_shelf_top_m",
            "approach_fork_height_m",
            "approach_speed_m_s",
            "stand_position_tolerance_m",
            "stand_angle_tolerance_rad",
            "stand_max_speed_m_s",
            "stand_min_support_n",
            "stand_dwell_ticks",
            "recipient_start_xy_m",
            "service_worker_yaw_rad",
        }
        if c.get("schema_version") in {
            "engram.swarm.mobile-service-geometry.v2",
            "engram.swarm.mobile-service-geometry.v3",
        }:
            keys |= {
                "stand_lift_travel_m",
                "stand_lift_target_m",
                "stand_lift_force_n",
                "stand_lift_speed_m_s",
                "stand_lift_mass_kg",
                "stand_rail_offset_m",
                "spare_pickup_offset_xy_m",
                "second_depleted_offset_xy_m",
                "bay_shelf_half_width_m",
                "solver_iterations",
                "solver_tolerance",
                "bay_connector_preload_m",
            }
        if (
            set(c) != keys
            or c["schema_version"]
            not in {
                "engram.swarm.mobile-service-geometry.v1",
                "engram.swarm.mobile-service-geometry.v2",
                "engram.swarm.mobile-service-geometry.v3",
            }
            or c["classification"] != "SYNTHETIC_NATIVE_COMPONENT_UNCALIBRATED"
        ):
            raise PhysicsError("INVALID_BATTERY_LAYOUT", "PROFILE_FIELDS")
        for k, v in c.items():
            if k in {"schema_version", "classification", "mechanism_profile_sha256"}:
                continue
            values = v if isinstance(v, list) else [v]
            if not all(
                type(x) in (int, float) and math.isfinite(x) and abs(x) <= 1000 for x in values
            ):
                raise PhysicsError("INVALID_BATTERY_LAYOUT", "NONFINITE_OR_UNBOUNDED")
        for field, length in {
            "pack_dimensions_m": 3,
            "bay_offset_m": 3,
            "recipient_target_xyz_m": 3,
            "service_worker_xy_m": 2,
            "stand_half_size_m": 3,
            "stand_position_m": 3,
            "recipient_start_xy_m": 2,
            "spare_pickup_offset_xy_m": 2,
            "second_depleted_offset_xy_m": 2,
        }.items():
            if field in c and (type(c[field]) is not list or len(c[field]) != length):
                raise PhysicsError("INVALID_BATTERY_LAYOUT", "PROFILE_VECTOR")
        if (
            c["pack_dimensions_m"] != list(DIMENSIONS)
            or c["pack_mass_kg"] != MASS_KG
            or not 0 < c["approach_speed_m_s"] <= 0.1
            or not 0 < c["stand_max_speed_m_s"] <= 0.01
            or not 0 < c["stand_position_tolerance_m"] <= 0.01
            or not 0 < c["stand_angle_tolerance_rad"] <= 0.03
            or not 0 < c["bay_bracket_mass_kg"] <= 1
            or not 100 <= c["stand_min_support_n"] <= 1000
            or type(c["stand_dwell_ticks"]) is not int
            or not 25 <= c["stand_dwell_ticks"] <= 1000
        ):
            raise PhysicsError("INVALID_BATTERY_LAYOUT", "UNQUALIFIED_BOUNDS")
        if c["schema_version"].endswith((".v2", ".v3")) and not (
            0 < c["stand_lift_target_m"] < c["stand_lift_travel_m"] <= 0.01
            and 0 < c["stand_lift_speed_m_s"] <= 0.005
            and 0 < c["stand_lift_force_n"] <= 1000
            and 1 <= c["stand_lift_mass_kg"] <= 50
            and 0.08 <= c["stand_rail_offset_m"] <= 0.2
            and 0.05 <= c["bay_shelf_half_width_m"] <= 0.08
            and type(c["solver_iterations"]) is int
            and 50 <= c["solver_iterations"] <= 500
            and 1e-12 <= c["solver_tolerance"] <= 1e-8
            and 0 < c["bay_connector_preload_m"] <= 0.0005
        ):
            raise PhysicsError("INVALID_BATTERY_LAYOUT", "STAND_LIFT_BOUNDS")
        return result

    def world_profile(self):
        from dataclasses import replace
        from .profiles import load_profile

        c = self.configuration
        p = load_profile()
        robots = tuple(
            replace(r, start_xy_m=tuple(c["recipient_start_xy_m"]))
            if r.name == "C1"
            else replace(
                r,
                start_xy_m=tuple(c["service_worker_xy_m"]),
                start_yaw_rad=c["service_worker_yaw_rad"],
            )
            if r.name == "S1"
            else r
            for r in p.robots
        )
        return replace(
            p,
            profile_id="engram.swarm.mobile-service-world." + c["schema_version"].rsplit(".", 1)[1],
            robots=robots,
        )

    @property
    def packs(self):
        return tuple("pack-" + r for r in ROSTER) + ("pack-spare-1", "pack-spare-2", "pack-spare-3")

    @property
    def bays(self):
        return ROSTER

    @property
    def depleted_cradles(self):
        return ("depleted-1", "depleted-2")

    @property
    def destinations(self):
        c = self.configuration
        x, y, _ = c["recipient_target_xyz_m"]
        z = c["pack_shelf_top_m"] + 0.06
        dx, dy = c.get("second_depleted_offset_xy_m", (-0.32, -0.75))
        return (
            SupportTarget("depleted-1", "pack-C1", Pose((x + 0.32, y - 0.75, z)), "depleted-1"),
            SupportTarget("depleted-2", "pack-C1", Pose((x + dx, y + dy, z)), "depleted-2"),
            SupportTarget(
                "C1-replacement", "pack-spare-1", Pose((x, y - 0.5, z)), "service-pack-shelf"
            ),
        )

    def compose(self, root, profile):
        import math

        world = root.find("worldbody")
        equality = root.find("equality")
        if equality is None:
            equality = ET.SubElement(root, "equality")
        c = self.configuration
        if "solver_iterations" in c:
            root.find("option").set("iterations", str(c["solver_iterations"]))
            root.find("option").set("tolerance", str(c["solver_tolerance"]))
        positions = {}
        orientations = {}
        for robot in profile.robots:
            base = world.find(f"body[@name='{robot.name}.base']")
            offset = c["bay_offset_m"]
            ET.SubElement(
                base, "site", name="bay-connector." + robot.name, pos=numbers(offset), size=".002"
            )
            ET.SubElement(
                base,
                "geom",
                name="bay-bracket." + robot.name,
                type="box",
                size=numbers((0.13, 0.01 + c["bay_connector_preload_m"], 0.07))
                if "bay_connector_preload_m" in c
                else ".13 .01 .07",
                pos=numbers((offset[0], offset[1] - 0.09, offset[2])),
                mass=str(c["bay_bracket_mass_kg"]),
            )
            cosine, sine = math.cos(robot.start_yaw_rad), math.sin(robot.start_yaw_rad)
            positions["pack-" + robot.name] = (
                robot.start_xy_m[0] + cosine * offset[0] - sine * offset[1],
                robot.start_xy_m[1] + sine * offset[0] + cosine * offset[1],
                0.22 + offset[2],
            )
            orientations["pack-" + robot.name] = (
                math.cos(robot.start_yaw_rad / 2),
                0,
                0,
                math.sin(robot.start_yaw_rad / 2),
            )
        x, y, z = c["recipient_target_xyz_m"]
        pack_z = c["pack_shelf_top_m"] + 0.06
        dx, dy = c.get("spare_pickup_offset_xy_m", (-0.32, -0.4))
        positions.update(
            {
                "pack-spare-1": (x + dx, y + dy, pack_z),
                "pack-spare-2": (x + 2, y - 2, pack_z),
                "pack-spare-3": (x + 2.5, y - 2, pack_z),
            }
        )
        for pack, pos in positions.items():
            body = ET.SubElement(
                world,
                "body",
                name="part." + pack,
                pos=numbers(pos),
                quat=numbers(orientations.get(pack, (1, 0, 0, 0))),
            )
            ET.SubElement(body, "freejoint")
            ET.SubElement(
                body,
                "geom",
                name="pack-geom." + pack,
                type="box",
                size=".12 .08 .06",
                mass="3.999" if c["schema_version"].endswith(".v3") else "4",
                friction=".8 .005 .0001",
            )
            ET.SubElement(
                body, "site", name="part." + pack + ".grasp.0", pos="0 0 .06", size=".002"
            )
            ET.SubElement(body, "site", name="pack-connector." + pack, size=".002")
            if c["schema_version"].endswith(".v3"):
                ET.SubElement(
                    body,
                    "geom",
                    name="pack-charge-port." + pack,
                    type="box",
                    pos="0 0 -.058",
                    size=".025 .025 .002",
                    mass=".001",
                    rgba=".8 .6 .15 1",
                )
            if "spare" in pack:
                top = c["pack_shelf_top_m"]
                ET.SubElement(
                    world,
                    "geom",
                    name="cradle-" + pack,
                    type="box",
                    size=numbers((0.15, 0.11, top / 2)),
                    pos=numbers((pos[0], pos[1], top / 2)),
                )
        top = c["pack_shelf_top_m"]
        for target in self.destinations:
            px, py, _ = target.pose.xyz_m
            ET.SubElement(
                world,
                "geom",
                name=target.support_geometry,
                type="box",
                size=numbers(
                    (
                        0.15,
                        c.get("bay_shelf_half_width_m", 0.11)
                        if target.name == "C1-replacement"
                        else 0.11,
                        top / 2,
                    )
                ),
                pos=numbers((px, py, top / 2)),
            )
        stand_parent = world
        if "stand_lift_travel_m" in c:
            stand_parent = ET.SubElement(
                world, "body", name="service-stand", pos=numbers(c["stand_position_m"])
            )
            ET.SubElement(
                stand_parent,
                "joint",
                name="service-stand.lift",
                type="slide",
                axis="0 0 1",
                range=numbers((0, c["stand_lift_travel_m"])),
                damping="100",
            )
            ET.SubElement(
                root.find("actuator"),
                "position",
                name="service-stand.lift",
                joint="service-stand.lift",
                kp="500000",
                kv="1000",
                ctrlrange=numbers((0, c["stand_lift_travel_m"])),
                forcerange=numbers((-c["stand_lift_force_n"], c["stand_lift_force_n"])),
            )
        ET.SubElement(
            stand_parent,
            "geom",
            name="service-stand-support",
            type="box",
            size=numbers(c["stand_half_size_m"]),
            pos=numbers((0, c["stand_rail_offset_m"], 0))
            if stand_parent is not world
            else numbers(c["stand_position_m"]),
            friction=".1 .001 .0001",
            **(
                {"mass": str(c["stand_lift_mass_kg"] / 2), "priority": "1"}
                if stand_parent is not world
                else {}
            ),
        )
        if stand_parent is not world:
            ET.SubElement(
                stand_parent,
                "geom",
                name="service-stand-support-right",
                type="box",
                size=numbers(c["stand_half_size_m"]),
                pos=numbers((0, -c["stand_rail_offset_m"], 0)),
                mass=str(c["stand_lift_mass_kg"] / 2),
                friction=".1 .001 .0001",
                priority="1",
            )
        ET.SubElement(
            world,
            "site",
            name="service-stand-anchor",
            pos=numbers(c["recipient_target_xyz_m"]),
            size=".002",
        )
        ET.SubElement(
            world.find("body[@name='C1.base']"), "site", name="C1.service-stand-anchor", size=".002"
        )
        ET.SubElement(
            equality,
            "weld",
            name="C1.service-stand",
            site1="C1.service-stand-anchor",
            site2="service-stand-anchor",
            active="false",
            solref=".01 1",
            **({"solimp": ".9999 .9999 .001 .5 2"} if "stand_lift_travel_m" in c else {}),
        )
        for robot in ROSTER:
            for pack in self.packs:
                ET.SubElement(
                    equality,
                    "weld",
                    name=f"bay-latch.{robot}.{pack}",
                    site1="bay-connector." + robot,
                    site2="pack-connector." + pack,
                    active="true" if pack == "pack-" + robot else "false",
                    solref=".01 1",
                    **({"solimp": ".9999 .9999 .001 .5 2"} if "stand_lift_travel_m" in c else {}),
                )

    def bind_mechanisms(self, root, bindings):
        from dataclasses import replace
        from .mechanisms import connector_name
        from .profiles import PhysicsError

        if bindings.profile_sha256 != self.configuration["mechanism_profile_sha256"]:
            raise PhysicsError("INVALID_BATTERY_LAYOUT", "MECHANISM_PROFILE")
        equality = root.find("equality")
        for pack in self.packs:
            ET.SubElement(
                equality,
                "weld",
                name=connector_name("S1", pack, 0),
                site1="S1.arm.connector",
                site2="part." + pack + ".grasp.0",
                active="false",
                solref=".01 1",
                torquescale=".1",
            )
        return replace(bindings, parts=bindings.parts + tuple(pack_part(p) for p in self.packs))

    def energy_profile(self, model):
        return self.energy_profile_from_actuators(
            tuple(model.actuator(i).name for i in range(model.nu))
        )

    def energy_profile_from_actuators(self, actuator_names):
        """Build the same inventory before compilation; World checks joint ownership."""
        from dataclasses import replace

        return replace(
            _pack_energy_profile(actuator_names, self),
            profile_id="mobile-pack-service-energy-"
            + self.configuration["schema_version"].rsplit(".", 1)[1],
            service_stand_actuator="service-stand.lift"
            if "stand_lift_travel_m" in self.configuration
            else None,
        )


def mounted_pack_binding(model, data, robot_name, pack_name):
    """Fresh exact connector ownership, never an exemption for arbitrary packs."""
    import mujoco
    import numpy as np

    try:
        body = model.body("part." + pack_name).id
        robot = model.body(robot_name + ".base").id
        bay = model.site("bay-connector." + robot_name).id
        pack = model.site("pack-connector." + pack_name).id
        bracket = model.geom("bay-bracket." + robot_name).id
        casing = model.geom("pack-geom." + pack_name).id
        latch = model.equality(f"bay-latch.{robot_name}.{pack_name}").id
    except KeyError:
        return None
    if not (
        data.eq_active[latch]
        and model.eq_type[latch] == mujoco.mjtEq.mjEQ_WELD
        and model.eq_objtype[latch] == mujoco.mjtObj.mjOBJ_SITE
        and model.eq_obj1id[latch] == bay
        and model.eq_obj2id[latch] == pack
        and model.site_bodyid[bay] == robot
        and model.site_bodyid[pack] == body
        and model.geom_bodyid[bracket] == robot
        and model.geom_bodyid[casing] == body
        and model.body_rootid[body] == body
    ):
        return None
    position = float(np.linalg.norm(data.site_xpos[bay] - data.site_xpos[pack]))
    rotation = data.site_xmat[bay].reshape(3, 3).T @ data.site_xmat[pack].reshape(3, 3)
    angle = float(np.arccos(np.clip((np.trace(rotation) - 1) / 2, -1, 1)))
    velocities = []
    for site in (bay, pack):
        velocity = np.zeros(6)
        mujoco.mj_objectVelocity(model, data, mujoco.mjtObj.mjOBJ_SITE, site, velocity, 0)
        velocities.append(velocity)
    relative = velocities[0] - velocities[1]
    if not (
        np.isfinite([position, angle, *relative]).all()
        and position <= 0.01
        and angle <= 0.03
        and np.linalg.norm(relative[:3]) <= 0.02
        and np.linalg.norm(relative[3:]) <= 0.02
    ):
        return None
    contacts = data.contact
    pair = tuple(sorted((bracket, casing)))
    matches = np.flatnonzero(
        ((contacts.geom1 == bracket) & (contacts.geom2 == casing))
        | ((contacts.geom2 == bracket) & (contacts.geom1 == casing))
    )
    force = 0.0
    for i in matches:
        if contacts[int(i)].dist <= 0 and contacts[int(i)].efc_address >= 0:
            value = np.zeros(6)
            mujoco.mj_contactForce(model, data, int(i), value)
            force += max(0.0, float(value[0]))
    return (int(body), pair) if np.isfinite(force) and force >= 0.05 else None
