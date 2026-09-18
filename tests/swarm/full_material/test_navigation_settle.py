"""Replay the observed browser-start timing through public native motion APIs."""

import unittest

from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components
from engram_swarm.sim.controllers import MotionCommand


class NavigationSettleTest(unittest.TestCase):
    def test_original_first_turn_completes_after_browser_start_idle(self):
        world = World(
            "browser-start-navigation",
            **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
        )
        # Observed accepted ticks from the failed canonical run, not state setters.
        world.advance(4350)
        for index, accepted in enumerate((4350, 9820)):
            if world.tick < accepted:
                world.advance(accepted - world.tick)
            command = MotionCommand(
                f"browser-start-{index}", "A1", "park", f"full-route-{index:03}", 5000, 0.45
            )
            world.submit(command)
            for _ in range(550):
                world.advance(10)
                status = world.command_status(command.execution_id)
                if status.phase in {"COMPLETED", "FAILED", "UNKNOWN", "STOPPED"}:
                    break
            print(status, world.observe("A1"), flush=True)
            self.assertEqual(status.phase, "COMPLETED", status)
            self.assertLessEqual(status.updated_tick - status.accepted_tick, 5000)


if __name__ == "__main__":
    unittest.main()
