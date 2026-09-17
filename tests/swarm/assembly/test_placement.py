"""Actuator placement into frozen mate from an explicit local commissioning layout."""

from dataclasses import replace
import unittest
import xml.etree.ElementTree as ET
import mujoco
from tests.swarm.assembly.trace import retain
from engram_swarm.controllers.manipulation import ManipulationCommand, ManipulationController
from tests.swarm.physics.test_construction import load_stock, make_world
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class MatePlacementTests(unittest.TestCase):
    def test_actual_mast_pickup_place_latch_and_release(self):
        self._place("success")

    def test_cancel_before_latch_returns_to_original_support(self):
        self._place("cancel")

    def test_lost_latch_during_release_verification_stays_unknown(self):
        self._place("fault")

    def test_cancel_after_latch_preserves_effect_as_unknown(self):
        self._place("cancel-latched")

    def _place(self, mode):
        construction = load_stock()
        root = ET.fromstring(make_world(construction).mjcf)
        # Test-only local workcell, frozen before compilation: all28 original
        # bodies/shapes retained, no runtime pose writes or stock access claim.
        poses = {
            "part.solar-01.base": "-8 7 0",
            "part.solar-01.mast": "-8 7.45 0",
            "A1.base": "-8 6.05 .22",
        }
        for name, pos in poses.items():
            body = root.find(f"worldbody/body[@name='{name}']")
            body.set("pos", pos)
            body.set(
                "quat",
                "0.7071067811865476 0 0 0.7071067811865476" if name == "A1.base" else "1 0 0 0",
            )
        bindings = mechanism_profile().compose(root, construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        retain(mode, model, data, controller, ET.tostring(root, encoding="unicode"))
        tick = 0

        def advance(count):
            nonlocal tick
            for _ in range(count):
                controller.update(tick)
                mujoco.mj_step(model, data)
                mujoco.mj_forward(model, data)
                tick += 1

        advance(500)
        pick = ManipulationCommand("mast-pick", "A1", "pickup", "solar-01.mast", 0, None, 15000)
        controller.submit(pick, tick)
        for _ in range(150):
            advance(100)
            retain(mode, model, data, controller)
            if controller.status("mast-pick").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        print("mast pickup", controller.status("mast-pick"))
        self.assertEqual(controller.status("mast-pick").phase, "HELD")
        controller.submit(
            replace(
                pick,
                execution_id="mast-place",
                kind="place",
                destination_name="solar-01.base-to-mast",
            ),
            tick,
        )
        if mode == "cancel":
            controller.cancel("mast-place", tick)
        for _ in range(180):
            advance(100)
            retain(mode, model, data, controller)
            if tick == 6000:
                from engram_swarm.controllers.manipulation import offset_pose, pose_distance

                target = offset_pose(controller.executions["mast-place"].goal, 0.2)
                print(
                    "approach diagnostic",
                    controller.observe("A1"),
                    target,
                    pose_distance(controller.observe("A1").tool_pose, target),
                )
            if tick % 1000 == 0:
                print(
                    tick,
                    controller.status("mast-place"),
                    controller.assembly.observe("solar-01.base-to-mast"),
                )
            if (
                mode in {"fault", "cancel-latched"}
                and controller.assembly.observe("solar-01.base-to-mast").latch_active
            ):
                before = controller.observe("A1").attached_part_name
                if mode == "fault":
                    data.eq_active[model.equality("assembly.solar-01.base-to-mast").id] = 0
                    advance(1)
                else:
                    controller.cancel("mast-place", tick)
                self.assertEqual(controller.status("mast-place").phase, "UNKNOWN")
                self.assertEqual(controller.observe("A1").attached_part_name, before)
                self.assertEqual(
                    bool(data.eq_active[model.equality("assembly.solar-01.base-to-mast").id]),
                    mode == "cancel-latched",
                )
                retain(mode, model, data, controller)
                print("native latch interruption", mode, controller.status("mast-place"))
                return
            if controller.status("mast-place").phase in {"PLACED", "STOPPED", "UNKNOWN", "FAILED"}:
                break
        print("mast placement", controller.status("mast-place"))
        self.assertEqual(
            controller.status("mast-place").phase, "STOPPED" if mode == "cancel" else "PLACED"
        )
        self.assertIsNone(controller.observe("A1").attached_part_name)
        self.assertEqual(
            controller.assembly.observe("solar-01.base-to-mast").latch_active, mode != "cancel"
        )
        self.assertEqual(int(data.eq_active.sum()), 0 if mode == "cancel" else 1)
