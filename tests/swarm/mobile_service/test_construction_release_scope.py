"""Original service admission that exposed the global construction-stow regression."""

import unittest

from engram_swarm.controllers.battery_service import ExchangeCommand
from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components


class ConstructionReleaseScopeServiceTests(unittest.TestCase):
    def test_installed_service_at_tick_5780_keeps_supported_departure(self):
        world = World(
            "construction-scoped-release-service",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        world.advance(5780)
        world.submit_battery_exchange(
            ExchangeCommand("service-at-5780", "C1", "pack-spare-1", "depleted-1")
        )
        previous = None
        while world.tick < 50000:
            status = world.battery_exchange_status()
            if status.phase != previous:
                print("actual service", world.tick, status, flush=True)
                previous = status.phase
            if status.phase in {"COMPLETED", "UNKNOWN", "FAILED"}:
                break
            critical = status.phase in {
                "CONNECTED_POSTCHECK",
                "POSTCHECK_RETURN",
                "DEPARTURE_CLEARANCE",
            }
            world.advance(1 if critical else 100)
        self.assertEqual(world.battery_exchange_status().phase, "COMPLETED")
        self.assertEqual(world._energy.service_snapshot()["installed"]["C1"], "pack-spare-1")
        self.assertEqual(
            world._manipulation.checkpoint_state()["release_profile"],
            "engram.swarm-demo/supported-release-stow-scoped.v3",
        )


if __name__ == "__main__":
    unittest.main()
