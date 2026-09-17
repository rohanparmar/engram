"""Opt-in World wear keeps native model and private cut coherent."""

from dataclasses import asdict
import hashlib
import json
import unittest
import mujoco
import numpy as np
from engram_swarm.sim import World, MotionCommand
from engram_swarm.sim.wear import ModuleSpec, WearProfile


class WorldWearTests(unittest.TestCase):
    def test_usage_is_checkpointed_with_mutated_model_and_measured_symptoms(self):
        profile = WearProfile(
            "world-test",
            (
                ModuleSpec(
                    "C1.drive-001", "C1", ("C1.wheel.left", "C1.wheel.right"), 0.8, 0.8, 2, 0.05
                ),
            ),
        )
        world = World("wear-integration", wear_profile=profile)
        world.submit(MotionCommand("move", "C1", "navigate", "work-c1", 5000, 0.65))
        world.advance(1000)
        cut = world.checkpoint_state()
        metadata = json.loads(cut.metadata_json)
        self.assertGreater(metadata["wear"]["state"]["modules"][0]["wear"], 0.8)
        self.assertEqual(metadata["wear"]["state"]["tick"], world.tick)
        self.assertEqual(metadata["wear"]["state"]["profile_sha256"], profile.sha256)
        self.assertEqual(
            metadata["wear"]["model_mjb_sha256"], hashlib.sha256(cut.model_mjb).hexdigest()
        )
        restored = mujoco.MjModel.from_binary_path("wear.mjb", {"wear.mjb": cut.model_mjb})
        for index, name in enumerate(profile.modules[0].actuator_names):
            np.testing.assert_array_equal(
                restored.actuator(name).forcerange,
                metadata["wear"]["state"]["modules"][0]["current_force_ranges"][index],
            )
        observation = asdict(world.wear_observation("C1.drive-001"))
        self.assertEqual(observation["tick"], 1000)
        self.assertTrue(any(abs(x) > 0 for x in observation["effort"]))
        self.assertNotIn("wear", observation)
        self.assertNotIn("wear", json.loads(World("legacy").checkpoint_state().metadata_json))

    def test_frozen_profile_binds_real_mechanisms_and_unrelated_modules_stay_unchanged(self):
        from pathlib import Path
        from engram_swarm.sim.mechanisms import Mechanisms

        root = Path(__file__).resolve().parents[3]
        raw = (root / "demo/swarm/wear/native-v1.json").read_bytes()
        profile = WearProfile.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())
        raw = (root / "demo/swarm/robots/mechanisms-v1.json").read_bytes()
        mechanisms = Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest())
        baseline = World("baseline", mechanisms=mechanisms)
        world = World("wear", mechanisms=mechanisms, wear_profile=profile)
        world.advance(20)
        cut = world.checkpoint_state()
        model = mujoco.MjModel.from_binary_path("w.mjb", {"w.mjb": cut.model_mjb})
        cut = baseline.checkpoint_state()
        original = mujoco.MjModel.from_binary_path("b.mjb", {"b.mjb": cut.model_mjb})
        affected = {a for m in profile.modules for a in m.actuator_names}
        for i in range(model.nu):
            if model.actuator(i).name in affected:
                self.assertLess(model.actuator_forcerange[i, 1], original.actuator_forcerange[i, 1])
            else:
                np.testing.assert_array_equal(
                    model.actuator_forcerange[i], original.actuator_forcerange[i]
                )
        self.assertEqual(
            {
                v["module_id"]
                for v in json.loads(world.checkpoint_state().metadata_json)["wear"]["state"][
                    "modules"
                ]
            },
            {m.module_id for m in profile.modules},
        )

    def test_same_bounded_robot_navigation_moves_less_with_disclosed_initial_wear(self):
        import math

        distances = []
        for initial in (0, 0.98):
            profile = WearProfile(
                "initial-wear-comparison",
                (
                    ModuleSpec(
                        "C1.drive", "C1", ("C1.wheel.left", "C1.wheel.right"), initial, 0, 2, 0.01
                    ),
                ),
            )
            world = World("navigation-comparison", wear_profile=profile)
            origin = world.observe("C1").pose
            world.submit(MotionCommand("compare", "C1", "navigate", "work-c1", 5000, 0.65))
            for _ in range(100):
                world.advance(10)
                self.assertLess(world.observe("C1").speed_m_s, 0.66)
            sample = world.observe("C1")
            distances.append(math.hypot(sample.pose.x_m - origin.x_m, sample.pose.y_m - origin.y_m))
        self.assertGreater(distances[0], 0.9)
        self.assertLess(distances[1], distances[0] * 0.5)
        print("native robot navigation 2s displacement_m", distances)

    def test_native_fault_does_not_publish_last_good_wear_diagnostic_as_current(self):
        from engram_swarm.sim import PhysicsError

        profile = WearProfile(
            "fault", (ModuleSpec("C1.drive", "C1", ("C1.wheel.left",), 0, 0.1, 2, 0.1),)
        )
        world = World("fault", wear_profile=profile)
        world.advance(1)
        previous = mujoco.get_mjcb_control()

        def fail(model, data):
            raise RuntimeError("intentional native fault")

        try:
            mujoco.set_mjcb_control(fail)
            with self.assertRaises(PhysicsError):
                world.advance(1)
        finally:
            mujoco.set_mjcb_control(previous)
        with self.assertRaises(PhysicsError):
            world.wear_observation("C1.drive")
