"""Explicit multi-mate placement; commissioning fixture is not campaign assembly."""

from dataclasses import replace
import unittest
import xml.etree.ElementTree as ET
import mujoco

from engram_swarm.controllers.manipulation import ManipulationCommand, ManipulationController
from tests.swarm.physics.test_construction import load_stock, make_world
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


def rack_fixture():
    construction = load_stock()
    root = ET.fromstring(make_world(construction).mjcf)
    for name, position in (
        ("part.rack-01.base", "-3 3 0"),
        ("part.rack-01.side-left", "-3.435 3 .008"),
        ("part.rack-01.side-right", "-2.565 3 .008"),
        ("part.rack-01.tray-lower", "-3 2.8 .051"),
        ("A1.base", "-3 1.9 .22"),
    ):
        body = root.find(f"worldbody/body[@name='{name}']")
        body.set("pos", position)
        body.set(
            "quat", ".7071067811865476 0 0 .7071067811865476" if name == "A1.base" else "1 0 0 0"
        )
    ET.SubElement(
        root.find("worldbody"),
        "geom",
        name="commissioning-tray-stage",
        type="box",
        pos="-3 2.8 .025",
        size=".38 .30 .025",
        friction=".8 .005 .0001",
    )
    # Disclosed static commissioning braces keep the unlatched tall walls upright
    # during their actual contact dwell. They are outside the tray workspace.
    for side, x in (("left", -3.465), ("right", -2.535)):
        ET.SubElement(
            root.find("worldbody"),
            "geom",
            name="commissioning-brace-" + side,
            type="box",
            pos=f"{x} 3.2 .3",
            size=".015 .10 .30",
        )
    bindings = mechanism_profile().compose(root, construction)
    model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
    data = mujoco.MjData(model)
    mujoco.mj_forward(model, data)
    return model, data, ManipulationController(model, data, bindings)


class MultiMatePlacementTests(unittest.TestCase):
    def test_explicit_two_mates_latch_independently_before_release(self):
        self._place(False)

    def test_loss_of_second_requested_latch_is_unknown(self):
        self._place(True)

    def _place(self, fault):
        place = ManipulationCommand(
            "place",
            "A1",
            "place",
            "rack-01.tray-lower",
            0,
            "rack-01.left-to-lower",
            20000,
            additional_mate_names=("rack-01.right-to-lower",),
        )
        model, data, controller = rack_fixture()
        tick = 0

        def advance(count, commission=False):
            nonlocal tick
            for _ in range(count):
                controller.update(tick)
                if commission:
                    for side in ("left", "right"):
                        controller.assembly.update(
                            "rack-01.base-to-" + side, "rack-01.side-" + side, ("A1",)
                        )
                mujoco.mj_step(model, data)
                mujoco.mj_forward(model, data)
                tick += 1

        advance(1000, True)
        self.assertEqual(int(data.eq_active.sum()), 2)
        pick = replace(
            place,
            execution_id="pick",
            kind="pickup",
            destination_name=None,
            additional_mate_names=(),
        )
        controller.submit(pick, tick)
        for _ in range(180):
            advance(100)
            if controller.status("pick").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        print("multi-mate pickup", controller.status("pick"), flush=True)
        self.assertEqual(controller.status("pick").phase, "HELD")
        for extras, reason in (
            (("rack-01.left-to-lower",), "ADDITIONAL_MATES"),
            (("rack-02.right-to-lower",), "MATE_PART_MISMATCH"),
        ):
            with self.assertRaisesRegex(ValueError, reason):
                controller.submit(replace(place, additional_mate_names=extras), tick)
        controller.submit(place, tick)
        self.assertEqual(controller.submit(place, tick), controller.status("place"))
        for _ in range(220):
            advance(100)
            second = controller.assembly.observe("rack-01.right-to-lower")
            if fault and second.latch_active:
                data.eq_active[model.equality("assembly.rack-01.right-to-lower").id] = 0
                advance(1)
                self.assertEqual(controller.status("place").phase, "UNKNOWN")
                self.assertEqual(controller.status("place").reason, "ASSEMBLY_LATCH_LOST")
                return
            if controller.status("place").phase in {"PLACED", "UNKNOWN", "FAILED"}:
                break
        print(
            "multi-mate placement",
            controller.status("place"),
            controller.assembly.observe(place.destination_name),
            second,
            flush=True,
        )
        if controller.status("place").phase != "PLACED":
            import numpy as np

            print("arm", controller.observe("A1"), flush=True)
            for index, contact in enumerate(data.contact):
                names = tuple(model.geom(int(g)).name for g in contact.geom)
                if any("rack-01.tray-lower" in n or "A1.arm." in n for n in names):
                    force = np.zeros(6)
                    mujoco.mj_contactForce(model, data, index, force)
                    if force[0] > 0.05:
                        print("native contact", names, force.tolist(), flush=True)
        self.assertEqual(controller.status("place").phase, "PLACED")
        self.assertIsNone(controller.observe("A1").attached_part_name)
        for name in (place.destination_name, *place.additional_mate_names):
            reading = controller.assembly.observe(name)
            self.assertTrue(reading.latch_active and reading.aligned and reading.support_observed)
            self.assertFalse(reading.latch_fault)
        self.assertEqual(int(data.eq_active.sum()), 4)
