"""Declared component workcell for physical, independently worn gripper modules.

This is a separate prototype tuple, not the installed construction world.
"""

from dataclasses import dataclass, replace
from pathlib import Path
import xml.etree.ElementTree as ET
from .mechanisms import Mechanisms, connector_name
from .profiles import load_profile
from .wear import WearProfile, ModuleSpec
from .batteries import pack_part
from engram_swarm.cad.types import Pose
from engram_swarm.controllers.manipulation import SupportTarget

OLD = "gripper-A1.base"
SPARE = "gripper-spare-1.base"
MODULES = (OLD, SPARE)
POSITIONS = {OLD: (1.25, 1.0, 1.135), SPARE: (1.25, 1.3, 1.135)}


def axis(name):
    return "module." + name + ".jaw"


def module_part(name):
    return replace(
        pack_part(name),
        template_name="replaceable-gripper-module",
        mass_kg=1.0,
        dimensions_m=(0.24, 0.28, 0.10),
        grasp_frames=(Pose((-0.08, 0, 0.05)),),
    )


@dataclass(frozen=True)
class ModuleLayout:
    version: str = "engram.swarm.module-service-component.v1"

    @property
    def destinations(self):
        return (
            SupportTarget("module-depleted-1", OLD, Pose((1.25, 1.6, 1.135)), "module-depleted-1"),
            SupportTarget("module-install-A1", SPARE, Pose(POSITIONS[OLD]), "module-stand-A1"),
        )

    def compose(self, root, bindings):
        world, equality, motors = (
            root.find("worldbody"),
            root.find("equality"),
            root.find("actuator"),
        )
        for name, pos in [
            ("module-stand-A1", POSITIONS[OLD]),
            ("module-spare-1", POSITIONS[SPARE]),
            ("module-depleted-1", (1.25, 1.6, 1.135)),
        ]:
            ET.SubElement(
                world,
                "geom",
                name=name,
                type="box",
                size=".15 .11 .04",
                pos=f"{pos[0]} {pos[1]} {pos[2] - 0.09}",
                rgba=".3 .3 .35 1",
            )
        for name in MODULES:
            x, y, z = POSITIONS[name]
            body = ET.SubElement(world, "body", name="part." + name, pos=f"{x} {y} {z}")
            ET.SubElement(body, "freejoint", name="part." + name + ".free")
            ET.SubElement(
                body,
                "geom",
                name="module." + name + ".casing",
                type="box",
                size=".12 .08 .05",
                mass=".9",
                friction=".8 .005 .0001",
                rgba=".7 .4 .1 1",
            )
            ET.SubElement(
                body, "site", name="part." + name + ".grasp.0", pos="-.08 0 .05", size=".002"
            )
            ET.SubElement(
                body, "site", name="module." + name + ".coupler", pos="0 0 .05", size=".002"
            )
            jaw = ET.SubElement(body, "body", name="module." + name + ".finger", pos="0 .12 0")
            ET.SubElement(
                jaw,
                "joint",
                name=axis(name),
                type="slide",
                axis="0 -1 0",
                range="0 .03",
                limited="true",
                damping="5",
            )
            ET.SubElement(
                jaw,
                "geom",
                name="module." + name + ".finger",
                type="box",
                size=".035 .01 .025",
                mass=".1",
                friction=".8 .005 .0001",
                rgba=".2 .2 .2 1",
            )
            ET.SubElement(
                motors,
                "motor",
                name=axis(name),
                joint=axis(name),
                gear="1",
                ctrllimited="true",
                ctrlrange="-20 20",
                forcelimited="true",
                forcerange="-20 20",
            )
            ET.SubElement(
                equality,
                "weld",
                name="module-coupler.A1." + name,
                site1="A1.arm.connector",
                site2="module." + name + ".coupler",
                active="true" if name == OLD else "false",
                solref=".01 1",
                solimp=".9999 .9999 .001 .5 2",
                torquescale=".5",
            )
            ET.SubElement(
                equality,
                "weld",
                name=connector_name("S1", name, 0),
                site1="S1.arm.connector",
                site2="part." + name + ".grasp.0",
                active="false",
                solref=".01 1",
                solimp=".9999 .9999 .001 .5 2",
                torquescale=".5",
            )
        # Fixed diagnostic load is physical and remains present throughout service.
        ET.SubElement(
            world,
            "geom",
            name="module-diagnostic-load",
            type="box",
            size=".03 .01 .025",
            pos="1.25 1.095 1.135",
            rgba=".2 .5 .8 1",
        )
        return replace(bindings, parts=bindings.parts + tuple(module_part(n) for n in MODULES))


def module_service_components():
    root = Path(__file__).resolve().parents[3]
    raw = (root / "demo/swarm/robots/mechanisms-v3.json").read_bytes()
    profile = load_profile()
    positions = {"S1": (1.2, 2.25), "A1": (0.6, 1.0)}
    profile = replace(
        profile,
        profile_id="module-service-component-v1",
        robots=tuple(
            replace(
                r,
                start_xy_m=positions.get(r.name, r.start_xy_m),
                start_yaw_rad=-1.5707963267948966 if r.name == "S1" else 0,
            )
            for i, r in enumerate(profile.robots)
        ),
    )
    wear = WearProfile(
        "module-service-component-wear-v1",
        tuple(
            ModuleSpec(
                n,
                "part." + n.removesuffix(".base"),
                (axis(n),),
                0.85 if n == OLD else 0,
                0.001,
                2,
                0.2,
            )
            for n in MODULES
        )
        + (
            ModuleSpec(
                "A1-drivetrain", "A1", ("A1.wheel.left", "A1.wheel.right"), 0.4, 0.001, 2, 0.2
            ),
        ),
    )
    return dict(
        profile=profile,
        mechanisms=Mechanisms.load(
            raw, expected_sha256="3481a3b6b409ebe1f739d32895b922ad628765098737a1ef4872c834609c2b1f"
        ),
        module_layout=ModuleLayout(),
        wear_profile=wear,
    )
