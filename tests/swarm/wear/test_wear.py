"""Actual native actuator dynamics, not lifecycle or hardware acceptance."""

from dataclasses import asdict, replace
import unittest
import mujoco
import numpy as np
from engram_swarm.sim.wear import ModuleSpec, WearProfile, WearSystem
from engram_swarm.sim.profiles import PhysicsError

XML = """<mujoco><option timestep=".002" gravity="0 0 0"/><worldbody>
<body name="C1.base"><joint name="drive" type="slide"/><geom type="sphere" size=".1" mass="1"/></body>
<body name="A1.base" pos="0 2 0"><joint name="tool" type="slide"/><geom type="sphere" size=".1" mass="1"/></body>
</worldbody><actuator><motor name="C1.drive" joint="drive" forcelimited="true" forcerange="-10 10"/>
<motor name="A1.tool" joint="tool" forcelimited="true" forcerange="-10 10"/></actuator></mujoco>"""


def profile(alpha=0.8, initial=0):
    return WearProfile(
        "qualification", (ModuleSpec("drive-001", "C1", ("C1.drive",), initial, alpha, 2, 0.05),)
    )


class NativeWearTests(unittest.TestCase):
    def test_usage_changes_same_native_command_and_preserves_unrelated_actuator(self):
        velocities = []
        for alpha in (0, 0.8):
            model = mujoco.MjModel.from_xml_string(XML)
            data = mujoco.MjData(model)
            wear = WearSystem(model, profile(alpha))
            data.ctrl[:] = 10
            for tick in range(1, 1001):
                mujoco.mj_step(model, data)
                wear.advance(data, end_tick=tick)
            velocities.append(float(data.qvel[0]))
            self.assertAlmostEqual(data.qvel[1], 20, places=7)
            self.assertEqual(tuple(model.actuator_forcerange[1]), (-10, 10))
            public = asdict(wear.observation("drive-001"))
            self.assertNotIn("wear", public)
            self.assertNotIn("force_fraction", public)
            self.assertTrue(np.isfinite(list(public["effort"])).all())
        self.assertLess(velocities[1], velocities[0] * 0.7)
        print("native same-command velocities", velocities)

    def test_idle_has_no_wear_and_wrong_step_or_nonfinite_is_atomic(self):
        model = mujoco.MjModel.from_xml_string(XML)
        data = mujoco.MjData(model)
        wear = WearSystem(model, profile())
        before = wear.checkpoint_state()
        for tick in range(1, 101):
            mujoco.mj_step(model, data)
            wear.advance(data, end_tick=tick)
        self.assertEqual(wear.checkpoint_state()["modules"], before["modules"])
        before = wear.checkpoint_state()
        bounds = model.actuator_forcerange.copy()
        with self.assertRaises(PhysicsError):
            wear.advance(data, end_tick=102)
        mujoco.mj_step(model, data)
        data.actuator_force[0] = float("nan")
        with self.assertRaises(PhysicsError):
            wear.advance(data, end_tick=101)
        self.assertEqual(wear.checkpoint_state(), before)
        np.testing.assert_array_equal(bounds, model.actuator_forcerange)

    def test_invalid_profile_or_binding_never_partially_mutates_native_model(self):
        original = profile().modules[0]
        for invalid in (
            replace(original, initial_wear=float("nan")),
            replace(original, minimum_force_fraction=0),
            replace(original, alpha_per_second=-1),
            replace(original, effort_exponent=8),
            replace(original, robot_name="A1"),
            replace(original, actuator_names=("missing",)),
        ):
            with self.subTest(invalid=invalid):
                model = mujoco.MjModel.from_xml_string(XML)
                before = model.actuator_forcerange.copy()
                with self.assertRaises(PhysicsError):
                    WearSystem(model, WearProfile("invalid", (invalid,)))
                np.testing.assert_array_equal(before, model.actuator_forcerange)
        model = mujoco.MjModel.from_xml_string(XML)
        with self.assertRaises(PhysicsError):
            WearSystem(model, WearProfile("duplicate", (original, original)))

    def test_wear_saturates_but_never_exceeds_frozen_force_bound(self):
        model = mujoco.MjModel.from_xml_string(XML)
        data = mujoco.MjData(model)
        wear = WearSystem(model, profile(10, 0.999))
        data.ctrl[0] = 10
        for tick in range(1, 1001):
            mujoco.mj_step(model, data)
            wear.advance(data, end_tick=tick)
        state = wear.checkpoint_state()["modules"][0]
        self.assertEqual(state["wear"], 1)
        np.testing.assert_allclose(model.actuator_forcerange[0], [-0.5, 0.5])
        self.assertLessEqual(abs(wear.observation("drive-001").effort[0]), 0.50000001)
