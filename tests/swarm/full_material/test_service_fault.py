"""Exact native fault boundary; injected error is not a physical qualification."""

from unittest.mock import patch
import unittest

from engram_swarm.controllers.battery_service import ExchangeCommand
from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components
from engram_swarm.sim.profiles import PhysicsError


class ServiceFaultTests(unittest.TestCase):
    def test_both_native_service_fault_boundaries_preserve_machine_reason(self):
        for boundary in ("before_control", "after_control"):
            with self.subTest(boundary=boundary):
                world = World(
                    "service-fault-token",
                    **construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256)),
                )
                world.advance(500)
                world.submit_battery_exchange(
                    ExchangeCommand("fault-token", "C1", "pack-spare-1", "depleted-1")
                )
                with patch.object(
                    world._battery_service,
                    boundary,
                    side_effect=PhysicsError("INVALID_BATTERY_SERVICE", "SERVICE_STAND_LOST"),
                ):
                    world.advance(1)
                status = world.battery_exchange_status()
                self.assertEqual(status.execution_id, "fault-token")
                self.assertEqual(status.phase, "UNKNOWN")
                self.assertEqual(status.reason, "INVALID_BATTERY_SERVICE.SERVICE_STAND_LOST")
                self.assertRegex(status.reason, r"^[A-Za-z0-9._-]{1,128}$")
                world.advance(10)
                self.assertEqual(world.battery_exchange_status().phase, "UNKNOWN")
