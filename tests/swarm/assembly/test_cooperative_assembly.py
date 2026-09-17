"""Paired original panel onto a commissioned, actually latched CAD support chain."""

from dataclasses import replace
import unittest
import xml.etree.ElementTree as ET
import mujoco
from tests.swarm.assembly.trace import retain
import numpy as np
from engram_swarm.controllers.manipulation import (
    CooperativeManipulationCommand,
    ManipulationController,
)
from tests.swarm.physics.test_construction import load_stock, make_world
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class CooperativeAssemblyTests(unittest.TestCase):
    def test_pair_places_original_panel_on_actual_cad_support(self):
        self._place(False)

    def test_pair_stows_both_released_tools_before_reporting_placed(self):
        self._place(True)

    def _place(self, stow):
        mode = "cooperative-stow" if stow else "cooperative"
        construction = load_stock()
        root = ET.fromstring(make_world(construction).mjcf)
        for part, pos in (
            ("base", "-8 7 0"),
            ("mast", "-8 7 .04"),
            ("rail", "-8 7 1.04"),
            ("panel", "-8 7.5 .51"),
        ):
            body = root.find(f"worldbody/body[@name='part.solar-01.{part}']")
            body.set("pos", pos)
            body.set("quat", "1 0 0 0")
        for robot, pos in (("A1", "-8.6 8.25 .22"), ("L1", "-7.4 8.25 .22")):
            body = root.find(f"worldbody/body[@name='{robot}.base']")
            body.set("pos", pos)
            body.set("quat", ".7071067811865476 0 0 -.7071067811865476")
        ET.SubElement(
            root.find("worldbody"),
            "geom",
            name="commissioning-panel-stage",
            type="box",
            pos="-8 7.5 .48",
            size=".95 .4 .02",
            friction=".8 .005 .0001",
        )
        bindings = mechanism_profile().compose(root, construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings, stow_after_release=stow)
        retain(mode, model, data, controller, ET.tostring(root, encoding="unicode"))
        tick = 0
        recorded_contact = False

        def advance(count, commission=False):
            nonlocal tick, recorded_contact
            for _ in range(count):
                controller.update(tick)
                if not recorded_contact and any(
                    e.reason in {"UNEXPECTED_MECHANISM_CONTACT", "MECHANISM_OVERLOAD"}
                    for e in controller.executions.values()
                ):
                    recorded_contact = True
                    collisions = []
                    for index, contact in enumerate(data.contact):
                        names = tuple(model.geom(int(g)).name for g in contact.geom)
                        if any(".arm." in n or "solar-01.panel" in n for n in names):
                            force = np.zeros(6)
                            mujoco.mj_contactForce(model, data, index, force)
                            if force[0] > 0.05:
                                collisions.append((names, force.tolist()))
                    print(
                        "actual approach contacts",
                        collisions,
                        controller.observe("A1"),
                        controller.observe("L1"),
                        data.body("part.solar-01.panel").xpos.tolist(),
                    )
                if commission:
                    controller.assembly.update("solar-01.base-to-mast", "solar-01.mast", ("A1",))
                    controller.assembly.update("solar-01.mast-to-rail", "solar-01.rail", ("A1",))
                mujoco.mj_step(model, data)
                mujoco.mj_forward(model, data)
                tick += 1

        advance(1000, True)
        self.assertEqual(int(data.eq_active.sum()), 2)
        pick = CooperativeManipulationCommand(
            "panel-pick", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 20000
        )
        controller.submit(pick, tick)
        for _ in range(150):
            advance(100)
            retain(mode, model, data, controller)
            if controller.status("panel-pick").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        print(
            "paired CAD pickup",
            controller.status("panel-pick"),
            controller.observe("A1"),
            controller.observe("L1"),
        )
        self.assertEqual(controller.status("panel-pick").phase, "HELD")
        controller.submit(
            replace(
                pick,
                execution_id="panel-place",
                kind="place",
                destination_name="solar-01.rail-to-panel",
                # Full construction material already freezes 30000 ticks for
                # place. Preserve the older fixture's 20000-tick command.
                max_duration_ticks=30000 if stow else pick.max_duration_ticks,
            ),
            tick,
        )
        for _ in range(320 if stow else 220):
            advance(100)
            retain(mode, model, data, controller)
            if tick % 1000 == 0:
                print(
                    tick,
                    controller.status("panel-place"),
                    controller.assembly.observe("solar-01.rail-to-panel"),
                )
            if controller.status("panel-place").phase in {"PLACED", "UNKNOWN", "FAILED"}:
                break
        print("paired CAD placement", controller.status("panel-place"))
        self.assertEqual(controller.status("panel-place").phase, "PLACED")
        self.assertTrue(controller.assembly.observe("solar-01.rail-to-panel").latch_active)
        self.assertIsNone(controller.observe("A1").attached_part_name)
        self.assertIsNone(controller.observe("L1").attached_part_name)
        self.assertEqual(int(data.eq_active.sum()), 3)
        if stow:
            for name in ("A1", "L1"):
                sample = controller.observe(name)
                base = data.body(name + ".base")
                local = base.xmat.reshape(3, 3).T @ (np.asarray(sample.tool_pose.xyz_m) - base.xpos)
                self.assertLessEqual(local[0], 0.8)
                self.assertLessEqual(abs(local[1]), 0.02)
                self.assertLess(max(abs(v) for v in sample.joint_velocities), 0.02)
