"""Optional native World mechanism seam; no transport or canonical custody claim."""

import json
import unittest

from engram_swarm.controllers.manipulation import LiftCommand
from engram_swarm.sim import MotionCommand, World
from tests.swarm.mechanisms.test_mechanisms import mechanism_profile


class WorldMechanismTests(unittest.TestCase):
    def test_world_drives_actual_lift_and_exports_mechanism_checkpoint(self):
        world = World("mechanism-world", mechanisms=mechanism_profile())
        world.submit_mechanism(LiftCommand("lift", "C1", 0.25, 4000))
        with self.assertRaisesRegex(ValueError, "ROBOT_BUSY"):
            world.submit(MotionCommand("drive", "C1", "navigate", "work-c1", 4000, 0.2))
        world.advance(3500)
        self.assertEqual(world.mechanism_status("lift").phase, "COMPLETED")
        self.assertEqual(world.mechanism_observation("C1").tick, world.tick)
        self.assertAlmostEqual(
            world.mechanism_observation("C1").joint_positions[0], 0.25, delta=0.003
        )
        self.assertEqual(len(world.evaluator_snapshot().wheel_controls_rad_s), 14)
        self.assertEqual(len(world.evaluator_snapshot().actuator_forces_nm), 14)
        metadata = json.loads(world.checkpoint_state().metadata_json)
        self.assertEqual(metadata["mechanisms"]["profile_sha256"], mechanism_profile().sha256)
        self.assertEqual(metadata["mechanisms"]["executions"]["lift"]["phase"], "COMPLETED")
        self.assertEqual(metadata["mechanisms"]["last_tick"], 3499)

    def test_expanded_energy_binding_accounts_real_lift_work(self):
        from dataclasses import replace
        import mujoco
        import numpy as np
        from tests.swarm.physics.test_energy_world import energy_profile

        profile = energy_profile()
        mechanisms = mechanism_profile()
        additions = {
            r["name"]: (
                (f"{r['name']}.lift.z",)
                if r["kind"] == "fork_lift"
                else tuple(f"{r['name']}.arm.{a}" for a in ("x", "y", "z", "roll", "pitch", "yaw"))
            )
            for r in mechanisms.configuration["robots"]
        }
        profile = replace(
            profile,
            robots=tuple(
                replace(r, actuator_names=r.actuator_names + additions.get(r.robot_name, ()))
                for r in profile.robots
            ),
        )
        with self.assertRaisesRegex(ValueError, "UNACCOUNTED_ACTUATOR"):
            World(
                "missing-mechanism-energy", mechanisms=mechanisms, energy_profile=energy_profile()
            )
        world = World("metered-lift", mechanisms=mechanisms, energy_profile=profile)
        model = mujoco.MjModel.from_xml_string(world.mjcf)
        data = mujoco.MjData(model)
        mujoco.mj_forward(model, data)
        world.submit_mechanism(LiftCommand("metered", "C1", 0.25, 4000))
        matched = 0.0
        wheel_ids = [
            model.actuator(f"{r.name}.wheel.{side}").id
            for r in world.profile.robots
            for side in ("left", "right")
        ]
        c1_ids = [
            model.actuator(name).id for name in ("C1.wheel.left", "C1.wheel.right", "C1.lift.z")
        ]
        for _ in range(750):
            world.advance()
            actual = world.evaluator_snapshot()
            data.ctrl[wheel_ids] = actual.wheel_controls_rad_s
            for name, axes in additions.items():
                data.ctrl[[model.actuator(axis).id for axis in axes]] = world.mechanism_observation(
                    name
                ).actuator_efforts
            mujoco.mj_step(model, data)
            matched += sum(
                max(float(data.actuator_force[i] * data.actuator_velocity[i]), 0) for i in c1_ids
            )
            mujoco.mj_forward(model, data)
            np.testing.assert_array_equal(data.qpos, actual.qpos)
            np.testing.assert_array_equal(data.qvel, actual.qvel)
        pack = next(p for p in world.energy_snapshot().packs if p.custody == "C1")
        self.assertAlmostEqual(
            pack.draw_wh, (25 * 750 + matched / 0.8) * (10 * 0.002 / 3600), places=12
        )
        self.assertGreater(matched, 0)

    def test_actual_cad_grasp_uses_world_tick_and_exports_custody(self):
        from dataclasses import replace
        import hashlib
        from engram_swarm.controllers.manipulation import ManipulationCommand
        from engram_swarm.sim import load_profile
        from tests.swarm.physics.test_construction import load_stock, STOCK, PROFILE, SCENE

        profile = load_profile(PROFILE)
        profile = replace(
            profile,
            robots=tuple(
                replace(r, start_xy_m=(-13.3, 7.75)) if r.name == "A1" else r
                for r in profile.robots
            ),
        )
        stock = json.loads(STOCK.read_bytes())
        stock["source_profile_sha256"] = profile.sha256
        construction = load_stock(json.dumps(stock).encode())
        world = World(
            "world-cad-grasp",
            profile=profile,
            mechanisms=mechanism_profile(),
            construction=construction,
            static_scene_mjcf=SCENE.read_text(),
            static_scene_sha256=hashlib.sha256(SCENE.read_bytes()).hexdigest(),
        )
        self.assertEqual(len(world.presentation_poses()), 70)
        world.advance(500)
        world.submit_mechanism(
            ManipulationCommand("pickup", "A1", "pickup", "solar-01.base", 0, None, 12000)
        )
        for _ in range(70):
            world.advance(100)
            if world.mechanism_status("pickup").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(world.mechanism_status("pickup").phase, "HELD")
        cut = json.loads(world.checkpoint_state().metadata_json)["mechanisms"]
        self.assertEqual(cut["attachments"], {"A1": "pickup"})
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, "solar-01.base")
        world.cancel_mechanism("pickup")
        for _ in range(60):
            world.advance(100)
            if world.mechanism_status("pickup").phase in {"STOPPED", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(world.mechanism_status("pickup").phase, "STOPPED")
        self.assertIsNone(world.mechanism_observation("A1").attached_part_name)

    def test_nonfinite_world_fault_retains_mechanism_execution_as_unknown(self):
        world = World("mechanism-fault", mechanisms=mechanism_profile())
        world.submit_mechanism(LiftCommand("lift-fault", "C1", 0.25, 4000))
        # Explicit native fault injection; the public World owns fault retention.
        world._data.qvel[world._model.joint("C1.lift.z").dofadr[0]] = float("nan")
        with self.assertRaisesRegex(ValueError, "NONFINITE_MECHANISM"):
            world.advance()
        self.assertEqual(world.tick, 0)
        self.assertEqual(world.mechanism_status("lift-fault").phase, "UNKNOWN")
        with self.assertRaisesRegex(ValueError, "PHYSICS_FAULT"):
            world.submit_mechanism(LiftCommand("later", "C2", 0.25, 4000))
        self.assertTrue(all(v == 0 for v in world.mechanism_observation("C1").actuator_efforts))

    def test_mechanism_dispatch_shares_execution_ids_and_worker_busy_boundary(self):
        world = World("mechanism-busy", mechanisms=mechanism_profile())
        world.submit(MotionCommand("drive", "C1", "navigate", "work-c1", 4000, 0.2))
        with self.assertRaisesRegex(ValueError, "ROBOT_BUSY"):
            world.submit_mechanism(LiftCommand("lift", "C1", 0.25, 4000))
        with self.assertRaisesRegex(ValueError, "IDEMPOTENCY_CONFLICT"):
            world.submit_mechanism(LiftCommand("drive", "C2", 0.25, 4000))
        command = LiftCommand("lift-other", "C2", 0.25, 4000)
        original = world.submit_mechanism(command)
        self.assertEqual(world.submit_mechanism(command), original)
        with self.assertRaisesRegex(ValueError, "IDEMPOTENCY_CONFLICT"):
            world.submit(MotionCommand("lift-other", "A1", "hold", None, 4000, 0))


if __name__ == "__main__":
    unittest.main()
