"""Independent public service evidence from the actual mobile exchange."""

import json
import unittest
from engram_swarm.controllers.battery_service import ExchangeCommand
from tests.swarm.composition.test_world import make_world


class ServiceReadingTests(unittest.TestCase):
    def test_actual_exchange_measured_postcheck_and_fresh_support_faults(self):
        world = make_world()
        self.assertTrue(hasattr(world, "battery_service_reading"))
        world.advance(500)
        world.submit_battery_exchange(
            ExchangeCommand("public-service", "C1", "pack-spare-1", "depleted-1")
        )
        for _ in range(100001):
            world.advance()
            if world.battery_exchange_status().phase in {"COMPLETED", "UNKNOWN"}:
                break
        self.assertEqual(world.battery_exchange_status().phase, "COMPLETED")
        world.advance(500)
        r = world.battery_service_reading()
        print("public service reading", json.dumps(r, sort_keys=True), flush=True)
        self.assertTrue(r["old_pack_cradle_binding_valid"])
        self.assertGreater(r["old_pack_support_force_n"], 1)
        self.assertTrue(r["replacement_bay_binding_valid"])
        self.assertTrue(r["replacement_bay_latch_active"])
        self.assertGreater(r["replacement_contact_force_n"], 0.05)
        self.assertFalse(r["old_pack_grasp_connector_active"])
        self.assertFalse(r["old_pack_bay_connector_active"])
        self.assertFalse(r["replacement_grasp_connector_active"])
        self.assertFalse(r["stand_latch_active"])
        self.assertFalse(r["recipient_isolated"])
        self.assertGreaterEqual(r["recipient_departure_distance_m"], 0.75)
        self.assertLess(r["postcheck_start_tick"], r["postcheck_peak_tick"])
        self.assertLess(r["postcheck_peak_tick"], r["postcheck_return_tick"])
        self.assertLess(r["postcheck_return_tick"], world.tick)
        self.assertGreaterEqual(r["postcheck_peak_position_m"], 0.045)
        self.assertLessEqual(r["postcheck_peak_position_m"], 0.055)
        self.assertLessEqual(abs(r["postcheck_return_position_m"]), 0.005)
        self.assertEqual(r["old_pack_at_isolation"], r["old_pack_current"])
        self.assertGreater(r["replacement_current"]["draw_wh"], r["replacement_before"]["draw_wh"])
        latch = world._model.equality("bay-latch.C1.pack-spare-1").id
        world._data.eq_active[latch] = 0
        self.assertFalse(world.battery_service_reading()["replacement_bay_binding_valid"])
        world._data.eq_active[latch] = 1
        support = world._model.geom("depleted-1").id
        old = int(world._model.geom_bodyid[support])
        world._model.geom_bodyid[support] = world._model.body("C1.base").id
        self.assertFalse(world.battery_service_reading()["old_pack_cradle_binding_valid"])
        world._model.geom_bodyid[support] = old
