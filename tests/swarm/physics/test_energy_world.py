"""Energy at the actual World boundary; no public transport or service claim."""

from dataclasses import asdict, replace
import hashlib
import json
from pathlib import Path
import unittest

import mujoco
import numpy as np

from engram_swarm.sim import MotionCommand, PhysicsError, World, load_profile
from engram_swarm.sim.energy import load_energy_profile


ROOT = Path(__file__).resolve().parents[3]


def energy_profile():
    return load_energy_profile((ROOT / "demo/swarm/physics/energy-v1.json").read_bytes())


class WorldEnergyTests(unittest.TestCase):
    def test_each_native_tick_accounts_idle_and_keeps_spare_energy_unchanged(self):
        world = World("energy-idle", energy_profile=energy_profile())
        initial = world.energy_snapshot()
        world.advance()
        state = world.energy_snapshot()
        packs = {pack.custody: pack for pack in state.packs}
        # Declared 10x model, 0.002 s tick: C1 25 W, spare worker C3 5 W,
        # service worker S1 28 W. No actuator work at the initial stationary step.
        self.assertAlmostEqual(packs["C1"].draw_wh, 0.0001388888888888889)
        self.assertAlmostEqual(packs["C3"].draw_wh, 0.00002777777777777778)
        self.assertAlmostEqual(packs["S1"].draw_wh, 0.00015555555555555556)
        for before, after in zip(initial.packs, state.packs):
            self.assertEqual(after.charge_input_wh, 0)
            self.assertEqual(after.unserved_wh, 0)
            self.assertAlmostEqual(before.energy_wh - after.energy_wh, after.draw_wh)
            if before.custody not in {"C1", "C2", "C3", "A1", "L1", "I1", "S1"}:
                self.assertEqual(before, after)
        world.advance(2)
        observed = world.energy_observation("C1")
        self.assertEqual((world.tick, world.energy_snapshot().tick, observed.tick), (3, 3, 3))
        self.assertEqual(observed.profile_sha256, energy_profile().sha256)
        self.assertEqual(world.energy_snapshot().audience, "PRIVATE_EVALUATOR")

    def test_depletion_preserves_completed_tick_and_deficit_then_holds_unknown(self):
        profile = energy_profile()
        profile = replace(
            profile,
            packs=tuple(
                replace(p, initial_energy_wh=0.00001) if p.custody == "C1" else p
                for p in profile.packs
            ),
        )
        world = World("energy-depletion", energy_profile=profile)
        reference = World("energy-depletion")
        command = MotionCommand("supply-limit", "C1", "navigate", "work-c1", 5000, 0.65)
        for item in (world, reference):
            item.submit(command)
        reference.advance()
        with self.assertRaises(PhysicsError) as caught:
            world.advance(10)
        self.assertEqual(caught.exception.reason, "ENERGY_DEPLETED")
        self.assertEqual(world.tick, 1)
        state = world.energy_snapshot()
        pack = next(p for p in state.packs if p.custody == "C1")
        self.assertEqual((state.tick, pack.energy_wh), (1, 0))
        self.assertAlmostEqual(pack.draw_wh, 0.00001)
        self.assertAlmostEqual(pack.unserved_wh, 0.0001288888888888889)
        actual, expected = world.evaluator_snapshot(), reference.evaluator_snapshot()
        self.assertEqual((actual.qpos, actual.qvel), (expected.qpos, expected.qvel))
        self.assertEqual(set(actual.wheel_controls_rad_s), {0.0})
        self.assertEqual(world.command_status(command.execution_id).phase, "UNKNOWN")
        for action in (lambda: world.advance(), world.checkpoint_state):
            with self.assertRaises(PhysicsError):
                action()
        self.assertEqual(world.tick, 1)
        self.assertEqual(world.energy_snapshot(), state)

    def test_initial_empty_supply_cannot_perform_even_one_native_tick(self):
        profile = energy_profile()
        profile = replace(
            profile,
            packs=tuple(
                replace(p, initial_energy_wh=0) if p.custody == "C1" else p for p in profile.packs
            ),
        )
        world = World("empty-supply", energy_profile=profile)
        before = world.evaluator_snapshot()
        state = world.energy_snapshot()
        with self.assertRaises(PhysicsError) as caught:
            world.advance()
        self.assertEqual(caught.exception.reason, "ENERGY_DEPLETED")
        self.assertEqual((world.tick, world.sim_time_s), (0, 0))
        self.assertEqual(world.evaluator_snapshot().qpos, before.qpos)
        self.assertEqual(world.energy_snapshot(), state)

    def test_profile_cannot_attribute_another_robots_actuators_or_invent_a_robot(self):
        profile = energy_profile()
        one, two, *others = profile.robots
        swapped = replace(
            profile,
            robots=(
                replace(one, actuator_names=two.actuator_names),
                replace(two, actuator_names=one.actuator_names),
                *others,
            ),
        )
        renamed = replace(
            profile,
            robots=(replace(one, robot_name="invented"), two, *others),
            packs=tuple(
                replace(p, custody="invented") if p.custody == one.robot_name else p
                for p in profile.packs
            ),
        )
        for invalid, reason in (
            (swapped, "ENERGY_ACTUATOR_OWNERSHIP"),
            (renamed, "ENERGY_ROBOT_BINDING"),
        ):
            with self.subTest(reason=reason):
                with self.assertRaises(PhysicsError) as caught:
                    World("bad-energy-binding", energy_profile=invalid)
                self.assertEqual(caught.exception.reason, reason)

    def test_native_accounting_rejection_pauses_without_claiming_an_accounted_tick(self):
        world = World("energy-sample-fault", energy_profile=energy_profile())
        command = MotionCommand("sample-fault", "C1", "navigate", "work-c1", 5000, 0.65)
        world.submit(command)
        before = world.energy_snapshot()
        previous = mujoco.get_mjcb_control()
        try:

            def corrupt_sample(model, data):
                # Actual native fault injection: keep actuation forces finite so
                # the invalid velocity reaches the energy sampling boundary.
                model.actuator_biastype[0] = int(mujoco.mjtBias.mjBIAS_NONE)
                data.actuator_velocity[0] = float("nan")

            mujoco.set_mjcb_control(corrupt_sample)
            with self.assertRaises(PhysicsError) as caught:
                world.advance()
        finally:
            mujoco.set_mjcb_control(previous)
        self.assertEqual(caught.exception.reason, "ENERGY_ACCOUNTING_NONFINITE_ACTUATOR")
        self.assertEqual(world.tick, 1)
        self.assertEqual(world.energy_snapshot(), before)
        self.assertEqual(world.command_status(command.execution_id).phase, "UNKNOWN")
        self.assertEqual(set(world.evaluator_snapshot().wheel_controls_rad_s), {0.0})
        with self.assertRaises(PhysicsError):
            world.advance()
        self.assertEqual(world.tick, 1)

    def test_private_checkpoint_commits_complete_energy_profile_state_and_source(self):
        profile = energy_profile()
        world = World("energy-cut", energy_profile=profile)
        world.advance(3)
        cut = world.checkpoint_state()
        metadata = json.loads(cut.metadata_json)
        energy = metadata["energy"]

        def encoded(value):
            return json.loads(json.dumps(asdict(value), allow_nan=False))

        self.assertEqual(energy["profile"], encoded(profile))
        self.assertEqual(energy["state"], encoded(world.energy_snapshot()))
        self.assertEqual(energy["state"]["tick"], metadata["tick"])
        self.assertEqual(energy["state"]["profile_sha256"], profile.sha256)
        self.assertEqual(
            energy["source_sha256"],
            hashlib.sha256((ROOT / "python/engram_swarm/sim/energy.py").read_bytes()).hexdigest(),
        )
        self.assertEqual(len(energy["state"]["packs"]), 10)
        self.assertEqual(energy["state"]["audience"], "PRIVATE_EVALUATOR")
        self.assertNotIn("energy", asdict(world.snapshot()))
        self.assertNotIn("energy", json.loads(World("energy-cut").checkpoint_state().metadata_json))


class WorldEnergyDynamicsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        from tests.swarm.physics.test_construction import load_stock

        cls.stock = load_stock()

    @staticmethod
    def world(stock, **options):
        scene = (ROOT / "demo/swarm/assets/authored-worksite-v1/scene.xml").read_bytes()
        return World(
            "energy-dynamics",
            profile=load_profile(ROOT / "demo/swarm/physics/construction-v1/profile.json")
            if stock is not None
            else None,
            static_scene_mjcf=scene.decode(),
            static_scene_sha256=hashlib.sha256(scene).hexdigest(),
            construction=stock,
            **options,
        )

    def test_disabled_mode_preserves_frames_and_complete_native_checkpoint(self):
        for stock in (None, self.stock):
            with self.subTest(construction=stock is not None):
                original = self.world(stock)
                disabled = self.world(stock, energy_profile=None)
                for world in (original, disabled):
                    world.advance(250)
                    world.submit(MotionCommand("disabled", "C1", "navigate", "work-c1", 5000, 0.65))
                    world.advance(300)
                self.assertEqual(original.snapshot(), disabled.snapshot())
                self.assertEqual(original.checkpoint_state(), disabled.checkpoint_state())
                self.assertIsNone(disabled.energy_snapshot())
                with self.assertRaises(PhysicsError) as caught:
                    disabled.energy_observation("C1")
                self.assertEqual(caught.exception.reason, "ENERGY_DISABLED")

    def test_matched_native_work_samples_precede_forward_in_both_integrator_paths(self):
        for stock in (None, self.stock):
            with self.subTest(construction=stock is not None):
                world = self.world(stock, energy_profile=energy_profile())
                # Independent native full-pipeline reference. Controls come from
                # the actual World controller; work is measured before mj_forward.
                model = mujoco.MjModel.from_xml_string(world.mjcf)
                data = mujoco.MjData(model)
                mujoco.mj_forward(model, data)
                indices = tuple(
                    int(model.actuator_outadr[model.actuator(f"C1.wheel.{side}").id])
                    for side in ("left", "right")
                )
                matched_work = replaced_work = 0.0
                for tick in range(550):
                    if tick == 250:
                        world.submit(
                            MotionCommand("metered", "C1", "navigate", "work-c1", 5000, 0.65)
                        )
                    world.advance()
                    actual = world.evaluator_snapshot()
                    data.ctrl[:] = actual.wheel_controls_rad_s
                    mujoco.mj_step(model, data)
                    matched_work += sum(
                        max(float(data.actuator_force[i] * data.actuator_velocity[i]), 0.0)
                        for i in indices
                    )
                    mujoco.mj_forward(model, data)
                    replaced_work += sum(
                        max(float(data.actuator_force[i] * data.actuator_velocity[i]), 0.0)
                        for i in indices
                    )
                    np.testing.assert_array_equal(data.qpos, actual.qpos)
                    np.testing.assert_array_equal(data.qvel, actual.qvel)
                # Independent application of the source equation: 25 W idle+aux,
                # 80% actuator efficiency, 10x acceleration, 0.002 s native ticks.
                expected = (25 * 550 + matched_work / 0.8) * (10 * 0.002 / 3600)
                after_forward = (25 * 550 + replaced_work / 0.8) * (10 * 0.002 / 3600)
                pack = next(p for p in world.energy_snapshot().packs if p.custody == "C1")
                self.assertAlmostEqual(pack.draw_wh, expected, places=12)
                self.assertGreater(abs(expected - after_forward), 1e-9)
                self.assertGreater(pack.draw_wh, 25 * 550 * (10 * 0.002 / 3600))
                self.assertAlmostEqual(80 - pack.energy_wh, pack.draw_wh, places=10)
                self.assertEqual((pack.charge_input_wh, pack.unserved_wh), (0, 0))
                self.assertEqual(world.energy_observation("C1").tick, 550)
