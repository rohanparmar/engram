"""Actual native integration-step boundaries, not reservation/counter charging."""

from dataclasses import replace
import unittest
import mujoco
from engram_swarm.sim.energy import ChargeConnection, ChargerSpec, EnergySystem
from tests.swarm.energy.test_energy import charging_model, energy_profile


class ContactBoundaryTests(unittest.TestCase):
    def test_disconnect_during_step_cannot_receive_charge_from_stale_contact(self):
        model = charging_model()
        data = mujoco.MjData(model)
        profile = replace(
            energy_profile(),
            chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 100, 0.8),),
        )
        system = EnergySystem(model, profile, run_id="boundary", epoch=1)
        data.qvel[0] = 100
        mujoco.mj_step(model, data)
        self.assertGreater(data.ncon, 0)
        sample = system.sample_step(data, end_tick=1)
        mujoco.mj_forward(model, data)
        self.assertEqual(data.ncon, 0)
        result = system.advance(
            data, end_tick=1, connections=(ChargeConnection("dock", "C1", 100),), sample=sample
        )
        self.assertEqual(result.flows[0].charge_input_wh, 0)

    def test_taper_and_hot_pack_reduce_or_stop_actual_contact_charge(self):
        charged = []
        for energy, temperature in ((20, 25), (90, 25), (20, 45)):
            model = charging_model()
            data = mujoco.MjData(model)
            profile = energy_profile()
            profile = replace(
                profile,
                packs=(
                    replace(
                        profile.packs[0],
                        initial_energy_wh=energy,
                        initial_temperature_c=temperature,
                    ),
                ),
                chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 100, 0.8),),
            )
            system = EnergySystem(model, profile, run_id="bounds", epoch=1)
            mujoco.mj_step(model, data)
            sample = system.sample_step(data, end_tick=1)
            mujoco.mj_forward(model, data)
            flow = system.advance(
                data, end_tick=1, connections=(ChargeConnection("dock", "C1", 100),), sample=sample
            ).flows[0]
            charged.append(flow.charge_input_wh)
        self.assertGreater(charged[0], 0)
        self.assertAlmostEqual(charged[1], charged[0] / 2)
        self.assertEqual(charged[2], 0)

    def test_passive_heating_cannot_grant_charge_across_thermal_ceiling(self):
        model = charging_model()
        data = mujoco.MjData(model)
        profile = energy_profile()
        profile = replace(
            profile,
            packs=(
                replace(
                    profile.packs[0],
                    initial_temperature_c=44,
                    ambient_temperature_c=100,
                    thermal_capacity_j_per_k=1,
                    cooling_w_per_k=10000,
                ),
            ),
            chargers=(ChargerSpec("dock", "dock.port", "original-test-pack-v1", 100, 0.8),),
        )
        system = EnergySystem(model, profile, run_id="hot-room", epoch=1)
        mujoco.mj_step(model, data)
        sample = system.sample_step(data, end_tick=1)
        mujoco.mj_forward(model, data)
        flow = system.advance(
            data, end_tick=1, connections=(ChargeConnection("dock", "C1", 100),), sample=sample
        ).flows[0]
        self.assertEqual(flow.charge_input_wh, 0)


if __name__ == "__main__":
    unittest.main()
