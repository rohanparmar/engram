"""Replay the observed browser-start timing through public native motion APIs."""

import unittest
import tempfile

from engram_swarm.sim import World
from engram_swarm.sim.composition import NAVIGATION_PROFILE_SHA256, construction_service_components
from engram_swarm.sim.controllers import MotionCommand


class NavigationSettleTest(unittest.TestCase):
    def test_versioned_tuple_admits_complete_original_material(self):
        from tests.swarm.full_material.test_gateway import native_material
        from tests.swarm.gateway.test_transport import NativeHost

        config = native_material(profile_sha256=NAVIGATION_PROFILE_SHA256)
        self.assertEqual(len(config.skills), 743)
        self.assertEqual(len({r.binding.task_name for r in config.skills}), 89)
        self.assertEqual(config.source_profile_sha256.hex(), NAVIGATION_PROFILE_SHA256)
        with tempfile.TemporaryDirectory(prefix="nav-v14-", dir="/tmp") as directory:
            host = NativeHost(directory)
            try:
                with host.client() as operator:
                    result = operator.request("initialize", config)
                    self.assertEqual(result.WhichOneof("result"), "ready", str(result))
            finally:
                host.stop()

    def test_original_first_turn_completes_after_browser_start_idle(self):
        world = World(
            "browser-start-navigation",
            **construction_service_components(bytes.fromhex(NAVIGATION_PROFILE_SHA256)),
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
