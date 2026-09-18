"""Retain carrier-v2's actual bounded failure; test_balance qualifies v3 success."""

import unittest

from tests.swarm.carrier import test_handoff
from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.controllers.transport import LoadedTransportCommand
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

    def test_unbalanced_v2_turn_expires_with_original_cargo_retained(self):
        world = self.make_world()
        world.advance(500)
        test_handoff.finish_mechanism(
            world,
            ManipulationCommand("load-pickup", "A1", "pickup", test_handoff.PART, 0, None, 15000),
            "HELD",
        )
        test_handoff.finish_transport(
            world,
            LoadedTransportCommand(
                "arm-back", ("A1",), test_handoff.PART, "arm-back", 30000, 0.05, True
            ),
        )
        command = LoadedTransportCommand(
            "arm-handoff", ("A1",), test_handoff.PART, "arm-handoff", 30000, 0.12
        )
        accepted = world.submit_transport(command)
        world.advance(command.max_duration_ticks)
        sample = world.observe("A1")
        target = next(zone for zone in world.profile.zones if zone.name == command.zone_name)
        print(
            "v2 original deadline", world.transport_status(command.execution_id), sample, flush=True
        )
        self.assertEqual(world.tick, accepted.accepted_tick + command.max_duration_ticks)
        self.assertNotEqual(world.transport_status(command.execution_id).phase, "COMPLETED")
        self.assertGreater(abs(sample.pose.y_m - target.y_m), 0.02)
        self.assertLess(abs(sample.pose.x_m - target.x_m), 0.02)
        self.assertLess(abs(sample.pose.yaw_rad - target.yaw_rad), 0.025)
        self.assertLessEqual(sample.speed_m_s, 0.02)
        self.assertLessEqual(abs(sample.yaw_rate_rad_s), 0.02)

        # Advance only the existing stop budget after the unchanged lease expires.
        # This observes the failure; it never grants more time to reach the goal.
        world.advance(world.profile.max_stop_ticks)
        failed = world.transport_status(command.execution_id)
        print("v2 expired turn", failed, world.mechanism_observation("A1"), flush=True)
        self.assertEqual((failed.phase, failed.reason), ("FAILED", "DEADLINE_EXCEEDED"))
        self.assertLessEqual(
            failed.updated_tick,
            accepted.accepted_tick + command.max_duration_ticks + world.profile.max_stop_ticks,
        )
        self.assertEqual(world.submit_transport(command), failed)
        self.assertEqual(world.mechanism_observation("A1").attached_part_name, test_handoff.PART)
        self.assertFalse(world.carrier_observation("C2")["occupied"])
        for name in ("A1", "C2"):
            after = world.energy_observation(name)
            print("actual energy after v2 refusal", after, flush=True)
            self.assertEqual(after.pack_id, "pack-" + name)
            self.assertGreater(after.soc_fraction, 0)
            self.assertLess(after.soc_fraction, self.before[name])
