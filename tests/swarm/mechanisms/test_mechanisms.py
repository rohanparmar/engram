"""Deterministic native mechanism qualification, not canonical custody or LIVE."""

import hashlib
import json
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

import mujoco
import numpy as np

from engram_swarm.sim.mechanisms import Mechanisms


ROOT = Path(__file__).resolve().parents[3]
PROFILE = ROOT / "demo/swarm/robots/mechanisms-v3.json"


def mechanism_profile():
    raw = PROFILE.read_bytes()
    return Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())


def calibration_root():
    # Deliberately separate anchored metrology fixture; integrated proof uses
    # the actual wheeled bases and untouched 28-part CAD inventory.
    root = ET.fromstring(
        '<mujoco><compiler angle="radian"/><option timestep=".002" '
        'integrator="implicitfast"/><worldbody><geom name="floor" '
        'type="plane" size="5 5 .1"/></worldbody><actuator/><sensor/></mujoco>'
    )
    for i, name in enumerate(("C1", "C2", "C3", "A1", "L1", "S1", "I1")):
        body = ET.SubElement(
            root.find("worldbody"), "body", name=f"{name}.base", pos=f"{i * 3} 0 .22"
        )
        ET.SubElement(body, "geom", type="box", size=".4 .25 .1", mass="60")
    return root


class MechanismNativeTests(unittest.TestCase):
    def test_profile_rejects_undeclared_fields_and_unsafe_velocity(self):
        original = json.loads(PROFILE.read_bytes())
        for mutate in (
            lambda v: v.update(agent_weld_toggle=True),
            lambda v: v["arm"].update(velocity_m_s=100),
            lambda v: v["arm"].update(z_range_m=[-2, 2]),
        ):
            value = json.loads(json.dumps(original))
            mutate(value)
            raw = json.dumps(value).encode()
            with self.assertRaisesRegex(ValueError, "INVALID_MECHANISM"):
                Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())

    def test_nonfinite_state_zeros_controls_and_marks_execution_unknown(self):
        from engram_swarm.controllers.manipulation import LiftCommand, ManipulationController

        root = calibration_root()
        bindings = mechanism_profile().compose(root, None)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        controller.submit(LiftCommand("finite", "C1", 0.25, 4000), 0)
        data.qvel[model.joint("C1.lift.z").dofadr[0]] = float("nan")
        with self.assertRaisesRegex(ValueError, "NONFINITE_MECHANISM"):
            controller.update(0)
        self.assertTrue(np.all(data.ctrl == 0))
        self.assertEqual(controller.status("finite").phase, "UNKNOWN")

    def test_native_joint_range_mismatch_is_rejected(self):
        from engram_swarm.controllers.manipulation import ManipulationController

        root = calibration_root()
        bindings = mechanism_profile().compose(root, None)
        root.find(".//joint[@name='C1.lift.z']").set("range", "0 2")
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        with self.assertRaisesRegex(ValueError, "NATIVE_AXIS_BINDING"):
            ManipulationController(model, data, bindings)

    def test_runtime_velocity_fault_retains_unknown_and_stops_target_motion(self):
        from engram_swarm.controllers.manipulation import LiftCommand, ManipulationController

        root = calibration_root()
        bindings = mechanism_profile().compose(root, None)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        controller.submit(LiftCommand("velocity-fault", "C1", 0.25, 4000), 0)
        # Explicit injected disturbance through the public native state fixture.
        data.qvel[model.joint("C1.lift.z").dofadr[0]] = 1
        mujoco.mj_forward(model, data)
        controller.update(0)
        self.assertEqual(controller.status("velocity-fault").phase, "UNKNOWN")
        self.assertEqual(controller.status("velocity-fault").reason, "MECHANISM_OVERSPEED")
        self.assertEqual(controller.cancel("velocity-fault", 0).phase, "UNKNOWN")
        with self.assertRaisesRegex(ValueError, "ROBOT_BUSY"):
            controller.submit(LiftCommand("later", "C1", 0.1, 4000), 0)

    def test_three_arms_physically_lift_their_rated_calibration_payloads(self):
        from dataclasses import replace
        from types import SimpleNamespace
        from engram_swarm.cad.types import Pose
        from engram_swarm.controllers.manipulation import (
            ManipulationCommand,
            ManipulationController,
        )
        from tests.swarm.physics.test_construction import load_stock

        root = calibration_root()
        template = load_stock().parts[0].part
        anchors = ET.SubElement(root, "equality")
        for robot in ("A1", "L1", "S1"):
            # Preserve dynamic-parent collision filtering while an explicit
            # calibration stand constrains each base to the world.
            ET.SubElement(root.find(f"worldbody/body[@name='{robot}.base']"), "freejoint")
            ET.SubElement(anchors, "weld", body1=f"{robot}.base")
        parts = []
        for robot, x, mass in (("A1", 9.9, 10), ("L1", 12.9, 10), ("S1", 15.9, 5)):
            name = f"calibration-{robot}-{mass}kg"
            part = replace(
                template, part_name=name, mass_kg=mass, grasp_frames=(Pose((0, 0, 0.05)),)
            )
            parts.append(SimpleNamespace(part=part))
            body = ET.SubElement(
                root.find("worldbody"), "body", name=f"part.{name}", pos=f"{x} 0 .05"
            )
            ET.SubElement(body, "freejoint")
            ET.SubElement(body, "geom", type="box", size=".15 .15 .05", mass=str(mass))
            ET.SubElement(body, "site", name=f"part.{name}.grasp.0", pos="0 0 .05", size=".001")
        bindings = mechanism_profile().compose(root, SimpleNamespace(parts=parts, mates=()))
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        for tick in range(7000):
            if tick == 500:
                for robot, part in zip(("A1", "L1", "S1"), parts):
                    controller.submit(
                        ManipulationCommand(
                            robot, robot, "pickup", part.part.part_name, 0, None, 6500
                        ),
                        tick,
                    )
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            if tick >= 500 and all(
                controller.status(robot).phase == "HELD" for robot in ("A1", "L1", "S1")
            ):
                break
        for robot, part in zip(("A1", "L1", "S1"), parts):
            sample = controller.observe(robot)
            print("rated payload", robot, controller.status(robot), sample)
            self.assertEqual(controller.status(robot).phase, "HELD")
            self.assertGreater(float(data.body(f"part.{part.part.part_name}").xpos[2]), 0.23)
            self.assertGreater(np.linalg.norm(sample.tool_force_n), part.part.mass_kg * 9)

    def test_rated_carrier_load_is_really_lifted(self):
        from engram_swarm.controllers.manipulation import LiftCommand, ManipulationController

        root = calibration_root()
        # Explicit 30kg calibration payload, not invented campaign stock.
        payload = ET.SubElement(
            root.find("worldbody"), "body", name="calibration-30kg", pos=".8 0 .145"
        )
        ET.SubElement(payload, "freejoint")
        ET.SubElement(
            payload, "geom", name="calibration-30kg", type="box", size=".2 .25 .04", mass="30"
        )
        bindings = mechanism_profile().compose(root, None)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        for tick in range(500):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        start = float(data.body("calibration-30kg").xpos[2])
        controller.submit(LiftCommand("rated-30kg", "C1", 0.25, 4000), 500)
        for tick in range(500, 4000):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        self.assertEqual(controller.status("rated-30kg").phase, "COMPLETED")
        self.assertGreater(float(data.body("calibration-30kg").xpos[2]) - start, 0.24)
        self.assertGreater(abs(controller.observe("C1").tool_force_n[2]), 290)

    def test_real_lift_joint_moves_with_bounded_force_and_keeps_parked_spare(self):
        from engram_swarm.controllers.manipulation import LiftCommand, ManipulationController

        root = calibration_root()
        bindings = mechanism_profile().compose(root, construction=None)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        initial = data.body("C1.lift").xpos.copy()
        controller.submit(LiftCommand("lift-1", "C1", 0.25, 4000), 0)
        forces = []
        for tick in range(3000):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            forces.append(abs(float(data.actuator_force[model.actuator("C1.lift.z").id])))
        self.assertGreater(data.body("C1.lift").xpos[2] - initial[2], 0.24)
        self.assertLess(data.body("C1.lift").xpos[2] - initial[2], 0.26)
        self.assertLessEqual(max(forces), 600)
        self.assertEqual(controller.status("lift-1").phase, "COMPLETED")
        self.assertEqual(model.nu, 21)
        self.assertEqual(len(bindings.body_names), 21)
        self.assertTrue(np.isfinite(data.qpos).all())
        with self.assertRaisesRegex(ValueError, "PARKED_REPLACEMENT"):
            controller.submit(LiftCommand("spare", "C3", 0.2, 4000), 3000)


class CadPickupTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from tests.swarm.physics.test_construction import load_stock, make_world

        cls.construction = load_stock()
        cls.original_xml = make_world(cls.construction).mjcf

    def test_original_side_facing_mast_is_physically_picked_up(self):
        from engram_swarm.controllers.manipulation import (
            ManipulationCommand,
            ManipulationController,
        )

        root = ET.fromstring(self.original_xml)
        root.find("worldbody/body[@name='A1.base']").set("pos", "-10.6 2.6 .22")
        bindings = mechanism_profile().compose(root, self.construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        for tick in range(12000):
            if tick == 500:
                original_pose = data.body("part.solar-01.mast").xpos.copy()
                original = float(original_pose[2])
                controller.submit(
                    ManipulationCommand("side", "A1", "pickup", "solar-01.mast", 0, None, 11000),
                    tick,
                )
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            if tick >= 500 and controller.status("side").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        print("side-facing pickup", controller.status("side"), controller.observe("A1"))
        self.assertEqual(controller.status("side").phase, "HELD")
        self.assertGreater(float(data.body("part.solar-01.mast").xpos[2]) - original, 0.18)
        self.assertEqual(int(data.eq_active.sum()), 1)
        tick += 1
        controller.cancel("side", tick)
        for tick in range(tick, tick + 6000):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            if controller.status("side").phase in {"STOPPED", "FAILED", "UNKNOWN"}:
                break
        print("side-facing return", controller.status("side"))
        self.assertEqual(controller.status("side").phase, "STOPPED")
        np.testing.assert_allclose(data.body("part.solar-01.mast").xpos, original_pose, atol=0.02)
        self.assertEqual(int(data.eq_active.sum()), 0)

    def test_blocked_approach_never_latches_or_lifts_the_part(self):
        from engram_swarm.controllers.manipulation import (
            ManipulationCommand,
            ManipulationController,
        )

        root = ET.fromstring(self.original_xml)
        root.find("worldbody/body[@name='A1.base']").set("pos", "-13.3 7.75 .22")
        ET.SubElement(
            root.find("worldbody"),
            "geom",
            name="fixture-approach-block",
            type="box",
            pos="-12.4 7.75 .22",
            size=".18 .18 .025",
        )
        bindings = mechanism_profile().compose(root, self.construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        for tick in range(500):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
        controller.submit(
            ManipulationCommand("blocked", "A1", "pickup", "solar-01.base", 0, None, 4000), 500
        )
        for tick in range(500, 10000):
            controller.update(tick)
            mujoco.mj_step(model, data)
            mujoco.mj_forward(model, data)
            if controller.status("blocked").phase in {"FAILED", "UNKNOWN"}:
                break
        print("blocked native terminal", controller.status("blocked"))
        self.assertIn(controller.status("blocked").phase, {"FAILED", "UNKNOWN"})
        self.assertEqual(controller.status("blocked").reason, "UNEXPECTED_MECHANISM_CONTACT")
        self.assertEqual(int(data.eq_active.sum()), 0)
        self.assertLess(abs(float(data.body("part.solar-01.base").xpos[2])), 0.001)

    def test_solo_heavy_panel_service_overload_and_changed_retry_refuse_before_controls(self):
        from engram_swarm.controllers.manipulation import (
            ManipulationCommand,
            ManipulationController,
        )

        root = ET.fromstring(self.original_xml)
        bindings = mechanism_profile().compose(root, self.construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        controller = ManipulationController(model, data, bindings)
        original = data.ctrl.copy()
        with self.assertRaisesRegex(ValueError, "COOPERATIVE_LIFT_REQUIRED"):
            controller.submit(
                ManipulationCommand("heavy", "A1", "pickup", "solar-01.panel", 0, None, 4000), 0
            )
        with self.assertRaisesRegex(ValueError, "PAYLOAD_EXCEEDED"):
            controller.submit(
                ManipulationCommand(
                    "heavy-service", "S1", "pickup", "solar-01.base", 0, None, 4000
                ),
                0,
            )
        np.testing.assert_array_equal(data.ctrl, original)
        self.assertEqual(int(data.eq_active.sum()), 0)

    def test_lost_connector_while_held_stays_unknown_and_preserves_custody(self):
        self._native_pickup_and_release(cancel=False, lose_connector=True)

    def test_cancel_returns_attached_part_to_observed_support_under_original_id(self):
        self._native_pickup_and_release(cancel=True)

    def test_native_cad_pickup_and_supported_release_preserve_the_28_part_inventory(self):
        self._native_pickup_and_release(cancel=False)

    def test_supported_release_stows_empty_arm_before_reporting_placed(self):
        self._native_pickup_and_release(cancel=False, stow=True)

    def test_support_loss_during_empty_stow_stays_unknown(self):
        self._native_pickup_and_release(cancel=False, stow=True, stow_fault=True)

    def test_exact_part_scope_keeps_construction_stow(self):
        self._native_pickup_and_release(cancel=False, stow=True, scoped_stow=True)

    def test_exact_part_scope_keeps_stow_support_loss_unknown(self):
        self._native_pickup_and_release(cancel=False, stow=True, scoped_stow=True, stow_fault=True)

    def test_empty_stow_retains_the_original_place_deadline(self):
        self._native_pickup_and_release(cancel=False, stow=True, stow_interrupt="deadline")

    def test_cancel_during_empty_stow_stops_under_original_execution(self):
        self._native_pickup_and_release(cancel=False, stow=True, stow_interrupt="cancel")

    def test_delayed_cancel_cannot_take_new_held_custody(self):
        self._native_pickup_and_release(False, stale_cancel=True)

    def _native_pickup_and_release(
        self,
        cancel,
        lose_connector=False,
        stale_cancel=False,
        stow=False,
        stow_fault=False,
        stow_interrupt=None,
        scoped_stow=False,
    ):
        from engram_swarm.cad.types import Pose
        from engram_swarm.controllers.manipulation import (
            ManipulationCommand,
            ManipulationController,
            SupportTarget,
        )

        root = ET.fromstring(self.original_xml)
        # Explicit commissioning fixture pose, before native compilation, beside
        # untouched original stock. No runtime qpos/part pose writes.
        root.find("worldbody/body[@name='A1.base']").set("pos", "-13.3 7.75 .22")
        bindings = mechanism_profile().compose(root, self.construction)
        model = mujoco.MjModel.from_xml_string(ET.tostring(root, encoding="unicode"))
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        target = SupportTarget("base-staging", "solar-01.base", Pose((-12.4, 7.85, 0.0)), "floor")
        controller = ManipulationController(
            model,
            data,
            bindings,
            destinations=(target,),
            stow_after_release=stow,
            release_stow_part_names=tuple(sorted(p.part_name for p in bindings.parts))
            if scoped_stow
            else None,
        )
        tick = 0

        def advance(count):
            nonlocal tick
            for _ in range(count):
                controller.update(tick)
                mujoco.mj_step(model, data)
                mujoco.mj_forward(model, data)
                tick += 1

        advance(500)
        part = model.body("part.solar-01.base").id
        original = data.xpos[part].copy()
        pickup = ManipulationCommand("pick-1", "A1", "pickup", "solar-01.base", 0, None, 15000)
        controller.submit(pickup, tick)
        trace = []
        for _ in range(150):
            advance(100)
            trace.append((tick, controller.status("pick-1").phase, data.xpos[part].tolist()))
            if controller.status("pick-1").phase == "HELD":
                break
        print("pickup trace", json.dumps(trace))
        self.assertEqual(controller.status("pick-1").phase, "HELD")
        self.assertGreater(data.xpos[part][2] - original[2], 0.18)
        self.assertEqual(int(data.eq_active.sum()), 1)
        if lose_connector:
            # Explicit physical fault injection; never interpreted as released custody.
            data.eq_active[:] = 0
            advance(1)
            self.assertEqual(controller.status("pick-1").phase, "UNKNOWN")
            self.assertEqual(controller.status("pick-1").reason, "GRASP_CONSTRAINT_LOST")
            self.assertEqual(controller.observe("A1").attached_part_name, "solar-01.base")
            return
        self.assertEqual(controller.submit(pickup, tick).accepted_tick, 500)
        from dataclasses import replace

        with self.assertRaisesRegex(ValueError, "IDEMPOTENCY_CONFLICT"):
            controller.submit(replace(pickup, max_duration_ticks=14999), tick)
        if cancel:
            self.assertEqual(controller.cancel("pick-1", tick).phase, "STOP_REQUESTED")
            key, final_phase, final_pose = "pick-1", "STOPPED", original
        else:
            controller.submit(
                ManipulationCommand(
                    "place-1",
                    "A1",
                    "place",
                    "solar-01.base",
                    0,
                    "base-staging",
                    4000 if stow_interrupt == "deadline" else 15000,
                ),
                tick,
            )
            key, final_phase, final_pose = "place-1", "PLACED", (-12.4, 7.85, 0)
        if stow_interrupt:
            final_phase = "FAILED" if stow_interrupt == "deadline" else "STOPPED"
        saw_stow = False
        for _ in range(150):
            advance(100)
            if controller.status(key).phase == "RELEASE_STOW":
                saw_stow = True
                if stow_interrupt == "cancel":
                    controller.cancel(key, tick)
            if stow_fault and controller.status(key).phase == "RELEASE_STOW":
                # Explicit physical support-loss injection after actual release.
                # This is negative evidence, never an accepted placement pose.
                address = model.joint("part.solar-01.base.free").qposadr[0]
                data.qpos[address + 2] += 0.2
                mujoco.mj_forward(model, data)
                from engram_swarm.sim.manipulation_observations import observe

                unsupported = observe(
                    controller, "A1", "solar-01.base", "solar-01.base.grasp.0", "base-staging"
                )
                self.assertFalse(unsupported.support_observed)
                self.assertEqual(unsupported.support_force_n, 0.0)
                self.assertFalse(unsupported.support_connector_active)
                advance(1)
                self.assertEqual(controller.status(key).phase, "UNKNOWN")
                self.assertEqual(controller.status(key).reason, "RELEASED_SUPPORT_LOST")
                self.assertIsNone(controller.observe("A1").attached_part_name)
                return
            if controller.status(key).phase == final_phase:
                break
        print("placement", tick, controller.status(key), data.xpos[part].tolist())
        self.assertEqual(controller.status(key).phase, final_phase)
        self.assertFalse(stow_fault, "release stow phase was never observed")
        np.testing.assert_allclose(data.xpos[part], final_pose, atol=0.02)
        if stow_interrupt:
            self.assertTrue(saw_stow)
            self.assertEqual(
                controller.status(key).reason,
                "DURATION_EXCEEDED" if stow_interrupt == "deadline" else "CANCELLED",
            )
            self.assertIsNone(controller.observe("A1").attached_part_name)
        if stow and not stow_interrupt:
            tool = controller.observe("A1").tool_pose
            base = data.body("A1.base")
            local = base.xmat.reshape(3, 3).T @ (np.asarray(tool.xyz_m) - base.xpos)
            self.assertLessEqual(local[0], 0.8)
            self.assertLessEqual(abs(local[1]), 0.02)
            self.assertLess(max(abs(v) for v in controller.observe("A1").joint_velocities), 0.02)
        if stale_cancel:
            controller.submit(replace(pickup, execution_id="pick-2"), tick)
            for _ in range(150):
                advance(100)
                if controller.status("pick-2").phase in {"HELD", "UNKNOWN", "FAILED"}:
                    break
            self.assertEqual(controller.status("pick-2").phase, "HELD")
            before = controller.checkpoint_state()
            with self.assertRaisesRegex(ValueError, "STALE_EXECUTION"):
                controller.cancel("pick-1", tick)
            self.assertEqual(controller.checkpoint_state(), before)
            self.assertEqual(controller.cancel("pick-2", tick).phase, "STOP_REQUESTED")
        self.assertEqual(int(data.eq_active.sum()), 1 if stale_cancel else 0)
        if not cancel and not stale_cancel and not stow_interrupt:
            from engram_swarm.sim.manipulation_observations import observe

            sample = observe(
                controller, "A1", "solar-01.base", "solar-01.base.grasp.0", "base-staging"
            )
            self.assertEqual(sample.support_name, "floor")
            self.assertTrue(sample.support_observed)
            self.assertGreater(sample.support_force_n, 0.05)
            self.assertLess(sample.support_position_error_m, 0.02)
            self.assertFalse(sample.grasp_connector_active)
            self.assertEqual(sample.grasp_connector_force_n, 0.0)
            self.assertFalse(sample.support_connector_active)
            self.assertFalse(sample.support_connector_binding_valid)
            self.assertFalse(sample.physical_effect_verified)
        self.assertEqual(
            len([n for n in range(model.nbody) if model.body(n).name.startswith("part.")]), 28
        )


if __name__ == "__main__":
    unittest.main()
