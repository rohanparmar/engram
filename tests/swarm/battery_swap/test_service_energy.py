"""Trusted service accounting preserves every existing pack history."""

from dataclasses import replace
import unittest
import mujoco
from tests.swarm.energy.test_energy import native_model, energy_profile
from engram_swarm.sim.energy import EnergySystem, PackSpec
from engram_swarm.sim.profiles import PhysicsError


class ServiceEnergyTests(unittest.TestCase):
    def test_isolated_draw_uses_external_supply_and_rebinding_preserves_old_pack(self):
        model = native_model()
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(
            profile,
            packs=profile.packs
            + (PackSpec("spare", 100, 1, 80, "cradle", "original-test-pack-v1", 48),),
        )
        energy = EnergySystem(model, profile, run_id="swap", epoch=1)
        old = energy.snapshot().packs[0]
        energy.isolate_for_service("C1", "job", 500)
        for tick in range(1, 501):
            mujoco.mj_step(model, data)
            energy.advance(data, end_tick=tick)
        self.assertEqual(energy.snapshot().packs[0], old)
        self.assertGreater(energy.service_snapshot()["supplied_wh"]["C1"], 0)
        energy.transfer_service_pack("job", "C1", "pack-C1", "C1", "depleted-1")
        energy.transfer_service_pack("job", "C1", "spare", "cradle", "C1")
        energy.connect_service_pack("C1", "job", "spare")
        self.assertEqual(energy.observation("C1").pack_id, "spare")
        mujoco.mj_step(model, data)
        energy.advance(data, end_tick=501)
        packs = {p.pack_id: p for p in energy.snapshot().packs}
        self.assertEqual(packs["pack-C1"].energy_wh, old.energy_wh)
        self.assertLess(packs["spare"].energy_wh, 80)
        self.assertEqual(len(packs), 2)

    def test_isolated_telemetry_and_invalid_transfers_fail_without_resetting_history(self):
        model = native_model()
        profile = energy_profile()
        energy = EnergySystem(model, profile, run_id="negative", epoch=1)
        energy.isolate_for_service("C1", "job", 500)
        with self.assertRaisesRegex(PhysicsError, "ISOLATED_PACK_TELEMETRY_UNAVAILABLE"):
            energy.observation("C1")
        before = energy.snapshot()
        for args in [
            ("other", "C1", "pack-C1", "C1", "depleted"),
            ("job", "C1", "pack-C1", "wrong", "depleted"),
            ("job", "C1", "missing", "C1", "depleted"),
        ]:
            with self.assertRaises(PhysicsError):
                energy.transfer_service_pack(*args)
            self.assertEqual(before, energy.snapshot())
        with self.assertRaises(PhysicsError):
            energy.connect_service_pack("C1", "wrong", "pack-C1")
        self.assertEqual(before, energy.snapshot())
