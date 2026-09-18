"""Cancellation keeps the original empty-arm custody boundary."""

import unittest

from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.sim import MotionCommand
from tests.swarm.full_material import test_mast_pickup


class PickupClearanceCancelTests(unittest.TestCase):
    def test_cancel_during_clearance_never_attaches_original_stock(self):
        fixture = test_mast_pickup.MastPickupTests()
        world = fixture.world()
        fixture.run_command(
            world,
            MotionCommand("approach", "A1", "park", "mast-pickup-component", 5000, 0.45),
            world.submit,
            world.command_status,
            "COMPLETED",
        )
        world.submit_mechanism(
            ManipulationCommand("cancel-pick", "A1", "pickup", "solar-01.mast", 0, None, 30000)
        )
        world.advance(100)
        self.assertEqual(world.mechanism_status("cancel-pick").phase, "PICKUP_CLEARANCE")
        world.cancel_mechanism("cancel-pick")
        for _ in range(52):
            world.advance(100)
            if world.mechanism_status("cancel-pick").phase == "STOPPED":
                break
        self.assertEqual(world.mechanism_status("cancel-pick").phase, "STOPPED")
        self.assertIsNone(world.mechanism_observation("A1").attached_part_name)
        reading = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
        self.assertFalse(reading.grasp_connector_active)
