"""Actual original-part handoff with the installed battery and energy components."""

import unittest

from tests.swarm.carrier.test_handoff import CarrierHandoffTests
from engram_swarm.sim import World
from engram_swarm.sim.composition import construction_service_components
from tests.swarm.carrier.test_material import CARRIER_PROFILE


class CarrierEnergyTests(unittest.TestCase):
    def make_world(self):
        self.world = World(
            "installed-carrier-energy", **construction_service_components(CARRIER_PROFILE)
        )
        self.before = {
            name: self.world.energy_observation(name).soc_fraction for name in ("A1", "C2")
        }
        print("commissioned carrier with installed energy", self.before, flush=True)
        return self.world

    def test_original_base_with_installed_energy(self):
        scenario = CarrierHandoffTests()
        scenario.make_world = self.make_world
        scenario.test_original_base_loads_on_forks_is_carried_and_retrieved_without_attachment()
        for name in ("A1", "C2"):
            after = self.world.energy_observation(name)
            print("actual energy after handoff", after, flush=True)
            self.assertGreater(after.soc_fraction, 0)
            self.assertLess(after.soc_fraction, self.before[name])
