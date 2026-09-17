"""Concurrent real custody and mobile service at the public World seam.

The full-v11 fixture commissions only A1 beside the original rack base;
this is a component concurrency regression, not original-start route acceptance.
"""

from dataclasses import asdict, replace
import json
import math
import unittest

from engram_swarm.controllers.battery_service import BatteryService, ExchangeCommand
from engram_swarm.controllers.manipulation import ManipulationCommand
from engram_swarm.sim import World
from engram_swarm.sim.batteries import commissioned_cell
from engram_swarm.sim.profiles import PhysicsError
from engram_swarm.sim.composition import (
    FULL_DIRECTORY,
    FULL_PROFILE_SHA256,
    construction_service_components,
)
from tests.swarm.physics.test_construction import load_stock


def make_world():
    components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
    profile = components["profile"]
    profile = replace(
        profile,
        robots=tuple(
            replace(robot, start_xy_m=(-12.3, 9.5), start_yaw_rad=-math.pi / 2)
            if robot.name == "A1"
            else robot
            for robot in profile.robots
        ),
    )
    stock = json.loads((FULL_DIRECTORY / "stock.json").read_bytes())
    stock["source_profile_sha256"] = profile.sha256
    components.update(profile=profile, construction=load_stock(json.dumps(stock).encode()))
    return World("service-worker-scope", **components)


class ServiceWorkerScopeTests(unittest.TestCase):
    def test_actual_occupied_service_tool_still_refuses_before_pack_changes(self):
        # Existing public BatteryService seam uses its anchored-recipient
        # component fixture; no attachment or controller state is injected.
        model, data, bindings, layout = commissioned_cell()
        service = BatteryService(model, data, bindings, layout)
        for _ in range(500):
            service.step()
        pickup = ManipulationCommand(
            "occupied-service-tool", "S1", "pickup", "pack-spare-1", 0, None, 15000
        )
        service.manipulation.submit(pickup, service.tick)
        for _ in range(15000):
            service.step()
            if service.manipulation.status(pickup.execution_id).phase in {
                "HELD",
                "FAILED",
                "UNKNOWN",
            }:
                break
        self.assertEqual(service.manipulation.status(pickup.execution_id).phase, "HELD")
        before = service.energy.snapshot()
        with self.assertRaisesRegex(PhysicsError, "SERVICE_TOOL_BUSY"):
            service.submit(ExchangeCommand("occupied-service", "C1", "pack-spare-1", "depleted-1"))
        self.assertEqual(service.status().phase, "IDLE")
        self.assertEqual(service.energy.snapshot(), before)
        self.assertTrue(service.connector_observation("pack-C1")["latch_active"])
        self.assertEqual(service.manipulation.observe("S1").attached_part_name, "pack-spare-1")

    def test_real_remote_custody_does_not_block_service_admission_or_departure(self):
        world = make_world()
        world.advance(500)
        pickup = ManipulationCommand("remote-base", "A1", "pickup", "rack-01.base", 0, None, 30000)
        world.submit_mechanism(pickup)
        for _ in range(300):
            world.advance(100)
            if world.mechanism_status(pickup.execution_id).phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(world.mechanism_status(pickup.execution_id).phase, "HELD")
        command = ExchangeCommand("concurrent-exchange", "C1", "pack-spare-1", "depleted-1")
        world.submit_battery_exchange(command)
        previous = None
        for _ in range(1000):
            world.advance(100)
            status = world.battery_exchange_status()
            if status.phase != previous:
                print("service with remote cargo", json.dumps(asdict(status)), flush=True)
                previous = status.phase
            self.assertEqual(world.mechanism_observation("A1").attached_part_name, pickup.part_name)
            self.assertEqual(world.mechanism_status(pickup.execution_id).phase, "HELD")
            if status.phase in {"COMPLETED", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(status.phase, "COMPLETED", status.reason)
        self.assertEqual(world.submit_battery_exchange(command), status)
        self.assertIsNone(world.mechanism_observation("S1").attached_part_name)
        reading = world.battery_service_reading()
        self.assertTrue(reading["replacement_bay_latch_active"])
        self.assertFalse(reading["stand_latch_active"])
        self.assertFalse(reading["recipient_isolated"])
        self.assertGreaterEqual(reading["recipient_departure_distance_m"], 0.75)
        self.assertEqual(reading["old_pack_at_isolation"], reading["old_pack_current"])
        self.assertGreater(reading["replacement_current"]["draw_wh"], 0)
        print(
            "completed concurrent service reading", json.dumps(reading, sort_keys=True), flush=True
        )


if __name__ == "__main__":
    unittest.main()
