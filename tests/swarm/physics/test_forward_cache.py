"""Real full-v5 dynamics: controls may reuse position/velocity stages only."""

import unittest

import mujoco

from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components


class ForwardCacheTests(unittest.TestCase):
    def test_control_updates_do_not_repeat_position_dynamics(self):
        world = World(
            "cache-native",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        world.advance(10)
        timer = mujoco.mjtTimer.mjTIMER_POS_COLLISION
        before = world._data.timer[timer].number
        world.advance(20)
        # Every step still has its fresh end-state collision/contact observation.
        self.assertEqual(world._data.timer[timer].number - before, 20)

    def test_actual_state_matches_full_pipeline_at_every_tick(self):
        import numpy as np

        from engram_swarm.controllers.manipulation import LiftCommand
        from engram_swarm.sim import MotionCommand
        from engram_swarm.sim.composition import installed_full_routes

        arguments = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        reference = World("differential", **arguments)
        optimized = World("differential", **arguments)
        # Declared before measuring: no tolerance broadening after seeing results.
        bounds = {"qpos": 1e-9, "qvel": 1e-9, "actuator_force": 1e-7, "qfrc_constraint": 1e-7}
        stage = installed_full_routes()["parents"][0]["stages"][0]
        previous = mujoco.get_mjcb_control()
        try:
            for tick in range(1000):
                if tick == 500:
                    for world in (reference, optimized):
                        world.submit(
                            MotionCommand(
                                "differential-navigation",
                                stage["robot_name"],
                                "park",
                                stage["zone_name"],
                                stage["max_duration_ticks"],
                                stage["max_speed_m_s"],
                            )
                        )
                        world.submit_mechanism(LiftCommand("differential-lift", "C1", 0.05, 4000))
                # A no-op native callback forces the unabridged existing pipeline.
                mujoco.set_mjcb_control(lambda _model, _data: None)
                reference.advance(1)
                mujoco.set_mjcb_control(None)
                optimized.advance(1)
                for name, bound in bounds.items():
                    np.testing.assert_allclose(
                        getattr(reference._data, name),
                        getattr(optimized._data, name),
                        atol=bound,
                        rtol=0,
                        err_msg=f"tick={tick + 1}, {name}",
                    )
                self.assertEqual(reference._data.ncon, optimized._data.ncon)
                for name in ("geom1", "geom2", "efc_address", "dist", "pos", "frame"):
                    np.testing.assert_array_equal(
                        getattr(reference._data.contact, name),
                        getattr(optimized._data.contact, name),
                    )
                self.assertEqual(
                    reference.mechanism_observation("C1"), optimized.mechanism_observation("C1")
                )
                self.assertEqual(reference.energy_snapshot(), optimized.energy_snapshot())
                self.assertEqual(reference.snapshot(), optimized.snapshot())
                self.assertEqual(
                    reference._data.eq_active.tolist(), optimized._data.eq_active.tolist()
                )
        finally:
            mujoco.set_mjcb_control(previous)

    def test_native_input_changes_and_external_callback_force_fresh_pipeline(self):
        world = World(
            "cache-invalidations",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        world.advance(10)
        timer = mujoco.mjtTimer.mjTIMER_POS_COLLISION
        for name in ("eq_active", "qfrc_applied", "xfrc_applied"):
            before = world._data.timer[timer].number
            array = getattr(world._data, name)
            if name == "eq_active":
                array[0] = not array[0]
            else:
                array.flat[0] = 0.001
            world.advance(1)
            self.assertEqual(world._data.timer[timer].number - before, 2, name)
        previous = mujoco.get_mjcb_control()
        try:
            mujoco.set_mjcb_control(lambda _model, _data: None)
            before = world._data.timer[timer].number
            world.advance(1)
            self.assertEqual(world._data.timer[timer].number - before, 2)
        finally:
            mujoco.set_mjcb_control(previous)

    def test_usage_driven_force_limits_and_wear_match_full_pipeline(self):
        import hashlib
        from pathlib import Path

        import numpy as np

        from engram_swarm.sim.wear import WearProfile

        raw = Path("demo/swarm/wear/native-v1.json").read_bytes()
        arguments = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        # Explicit synthetic composition for differential derating, not the
        # immutable full-v5 tuple or an acceptance claim for that composition.
        arguments["wear_profile"] = WearProfile.load(
            raw, expected_sha256=hashlib.sha256(raw).hexdigest()
        )
        reference, optimized = (World("wear-differential", **arguments) for _ in range(2))
        previous = mujoco.get_mjcb_control()
        try:
            for _ in range(250):
                mujoco.set_mjcb_control(lambda _model, _data: None)
                reference.advance(1)
                mujoco.set_mjcb_control(None)
                optimized.advance(1)
                for name in ("qpos", "qvel", "actuator_force", "qfrc_constraint"):
                    np.testing.assert_array_equal(
                        getattr(reference._data, name), getattr(optimized._data, name)
                    )
                np.testing.assert_array_equal(
                    reference._model.actuator_forcerange, optimized._model.actuator_forcerange
                )
                self.assertEqual(
                    reference._wear.checkpoint_state(), optimized._wear.checkpoint_state()
                )
                self.assertEqual(reference.energy_snapshot(), optimized.energy_snapshot())
        finally:
            mujoco.set_mjcb_control(previous)
