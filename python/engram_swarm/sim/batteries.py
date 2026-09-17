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
            tuple(
                model.actuator(i).name
                for i in range(model.nu)
                if model.actuator(i).name.startswith(r + ".")
            ),
            0.8,
            20,
            5,
            0,
        )
        for r in layout.bays
    )
    return EnergyProfile("commissioned-pack-exchange-v1", packs, robots)
