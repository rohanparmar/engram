"""Original flat stock, fixed grasp and native actuator-only reorientation."""

from dataclasses import replace
import unittest
import xml.etree.ElementTree as ET
import mujoco
import numpy as np
from engram_swarm.sim.mechanisms import connector_name
from tests.swarm.assembly.trace import retain
from engram_swarm.controllers.manipulation import ManipulationCommand, ManipulationController
from tests.swarm.physics.test_construction import load_stock, make_world
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class FlatStockTests(unittest.TestCase):
    def test_original_flat_mast_rotates_into_named_mate(self):
        self._place("mast")

    def test_original_flat_rack_side_contact_blocker_remains_failed(self):
        self._place("rack", "blocked")

    def test_rotation_cancel_returns_original_flat_part_to_support(self):
        self._place("mast", "cancel")

    def test_rotation_grasp_loss_retains_unknown_custody(self):
        self._place("mast", "loss")

    def test_rotation_collision_cannot_report_installation(self):
        self._place("mast", "collision")

    def test_unreachable_rotation_clearance_refuses_before_effect(self):
        self._place("mast", "unreachable")

    def _place(self, kind, mode="success"):
        construction = load_stock()
        root = ET.fromstring(make_world(construction).mjcf)
        # Only robot and receiving base are commissioned before compilation.
        # The original loose mast and all other stock retain their exact poses.
        if kind == "mast":
            part_name, mate_name = "solar-01.mast", "solar-01.base-to-mast"
            root.find("worldbody/body[@name='A1.base']").set("pos", "-10.6 2.56 .22")
            root.find("worldbody/body[@name='part.solar-01.base']").set("pos", "-9.65 2.45 0")
        else:
            part_name, mate_name = "rack-01.side-left", "rack-01.base-to-left"
            root.find("worldbody/body[@name='A1.base']").set("pos", "-13.55 4.65 .22")
            base = root.find("worldbody/body[@name='part.rack-01.base']")
            base.set("pos", "-13.28 5.48 0")
            base.set("quat", ".7071067811865476 0 0 .7071067811865476")
        if mode == "collision":
            ET.SubElement(
                root.find("worldbody"),
                "geom",
                name="rotation-blocker",
                type="box",
                pos="-9.30 3.2 1.09",
                size=".04 .12 .04",
            )
        if mode == "unreachable":
            # Keep the high receiving stage out of the pickup sweep, so this
            # negative actually reaches the place/rotation admission boundary.
            root.find("worldbody/body[@name='part.solar-01.base']").set("pos", "-9.45 1.95 1.3")
            ET.SubElement(
                root.find("worldbody"),
                "geom",
                name="receiving-stage",
                type="box",
                pos="-9.45 1.95 1.28",
                size=".4 .3 .02",
            )
        bindings = mechanism_profile().compose(root, construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        retain(kind + "-" + mode, model, data, controller, ET.tostring(root, encoding="unicode"))
        tick = 0
        contact_recorded = False

        def advance(count):
            nonlocal tick, contact_recorded
            for _ in range(count):
                controller.update(tick)
                if not contact_recorded and any(
                    e.reason == "UNEXPECTED_MECHANISM_CONTACT"
                    for e in controller.executions.values()
                ):
                    contact_recorded = True
                    contacts = []
                    for index, contact in enumerate(data.contact):
                        force = np.zeros(6)
                        mujoco.mj_contactForce(model, data, index, force)
                        names = [model.geom(int(g)).name for g in contact.geom]
                        if force[0] > 0.05 and any("A1.arm" in n for n in names):
                            contacts.append((names, force.tolist()))
                    print("actual mechanism contact", contacts, flush=True)
                mujoco.mj_step(model, data)
                mujoco.mj_forward(model, data)
                tick += 1

        advance(500)
        command = ManipulationCommand("flat-pick", "A1", "pickup", part_name, 0, None, 30000)
        print(
            "admission native",
            data.body("A1.base").xpos.tolist(),
            data.body(f"part.{part_name}").xpos.tolist(),
            controller.observe("A1"),
            flush=True,
        )
        controller.submit(command, tick)
        for _ in range(250):
            advance(100)
            retain(kind + "-" + mode, model, data, controller)
            if controller.status("flat-pick").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        print("pickup", controller.status("flat-pick"), controller.observe("A1"), flush=True)
        if mode == "blocked":
            self.assertEqual(controller.status("flat-pick").phase, "FAILED")
            self.assertEqual(controller.status("flat-pick").reason, "UNEXPECTED_MECHANISM_CONTACT")
            self.assertIsNone(controller.observe("A1").attached_part_name)
            self.assertFalse(controller.assembly.observe(mate_name).latch_active)
            return
        self.assertEqual(controller.status("flat-pick").phase, "HELD")
        place = replace(
            command, execution_id="flat-place", kind="place", destination_name=mate_name
        )
        if mode == "unreachable":
            before_ctrl = data.ctrl.copy()
            with self.assertRaisesRegex(ValueError, "UNREACHABLE_WORKSPACE"):
                controller.submit(place, tick)
            np.testing.assert_array_equal(data.ctrl, before_ctrl)
            self.assertEqual(controller.observe("A1").attached_part_name, part_name)
            self.assertFalse(controller.assembly.observe(mate_name).latch_active)
            return
        controller.submit(place, tick)
        rotation_started = None
        interrupted = False
        phases = set()
        for _ in range(360):
            advance(100)
            retain(kind + "-" + mode, model, data, controller)
            status = controller.status("flat-place")
            if status.phase == "PLACE_ROTATE" and rotation_started is None:
                rotation_started = tick
            if not interrupted and rotation_started is not None and tick - rotation_started >= 500:
                if mode == "cancel":
                    controller.cancel("flat-place", tick)
                    interrupted = True
                elif mode == "loss":
                    data.eq_active[model.equality(connector_name("A1", part_name, 0)).id] = 0
                    interrupted = True

            phases.add(status.phase)
            if tick % 1000 == 0:
                print(tick, status, controller.observe("A1"), flush=True)
            if status.phase in {"PLACED", "STOPPED", "UNKNOWN", "FAILED"}:
                break
        print(
            "placement",
            status,
            "phases",
            sorted(phases),
            controller.assembly.observe(mate_name),
            flush=True,
        )
        if mode in {"collision", "loss"}:
            self.assertEqual(status.phase, "UNKNOWN")
            self.assertFalse(controller.assembly.observe(mate_name).latch_active)
            self.assertEqual(controller.observe("A1").attached_part_name, part_name)
            return
        if mode == "cancel":
            self.assertTrue(interrupted)
            self.assertEqual(status.phase, "STOPPED")
            self.assertFalse(controller.assembly.observe(mate_name).latch_active)
            self.assertIsNone(controller.observe("A1").attached_part_name)
            original = next(p.pose for p in construction.parts if p.part.part_name == part_name)
            np.testing.assert_allclose(
                data.body("part." + part_name).xpos, original.xyz_m, atol=0.02
            )
            return
        self.assertEqual(status.phase, "PLACED")
        self.assertIsNone(controller.observe("A1").attached_part_name)
        self.assertTrue(controller.assembly.observe(mate_name).latch_active)
