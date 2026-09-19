"""Actual installed-energy experiment; opt-in does not qualify the frozen v2 tuple."""

import unittest

from tests.swarm.carrier import test_energy
from engram_swarm.sim import World
from engram_swarm.sim.composition import CARRIER_PROFILE_SHA256, construction_service_components


class CarrierDriftTests(unittest.TestCase):
    def test_same_original_part_and_deadlines_with_position_recovery(self):
        scenario = test_energy.CarrierEnergyTests()

        def make_world():
            scenario.world = World(
                "carrier-drift-recovery-experiment",
                **construction_service_components(bytes.fromhex(CARRIER_PROFILE_SHA256)),
                loaded_alignment_drift_recovery=True,
            )
            scenario.before = {
                name: scenario.world.energy_observation(name).soc_fraction for name in ("A1", "C2")
            }
            return scenario.world

        scenario.make_world = make_world
        scenario.test_original_base_with_installed_energy()
