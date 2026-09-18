"""Public fork telemetry observes original cargo independently of custody claims."""

import math
import unittest

from tests.swarm.carrier.test_handoff import PART, carrier_world


class CarrierReadingsTests(unittest.TestCase):
    def test_empty_forks_do_not_claim_original_part_support(self):
        world = carrier_world()
        world.advance(50)
        sample = world.carrier_observation("C2")
        self.assertEqual(sample["part_name"], PART)
        self.assertEqual(sample["support_target_name"], "C2-base-support")
        self.assertEqual(len(sample["fork_contact_force_n"]), 2)
        self.assertEqual(sample["fork_contact_force_n"], (0.0, 0.0))
        self.assertFalse(sample["supported"])
        self.assertFalse(sample["occupied"])
        self.assertFalse(sample["physical_effect_verified"])
        self.assertGreater(sample["position_error_m"], 0.02)
        for field in (
            "relative_angular_speed_rad_s",
            "carrier_speed_m_s",
            "carrier_yaw_rate_rad_s",
        ):
            self.assertTrue(math.isfinite(sample[field]))
            self.assertGreaterEqual(sample[field], 0.0)
        self.assertEqual(len(sample["part_pose"].xyz_m), 3)
        self.assertEqual(len(sample["support_pose"].quaternion_xyzw), 4)

    def test_named_carrier_support_has_no_floor_latch_or_false_support(self):
        world = carrier_world()
        world.advance(50)
        sample = world.manipulation_observation("A1", PART, PART + ".grasp.0", "C2-base-support")
        self.assertFalse(sample.support_connector_active)
        self.assertFalse(sample.support_connector_binding_valid)
        self.assertFalse(sample.support_observed)
        self.assertEqual(sample.support_contact_force_n, 0)
        self.assertGreater(sample.support_position_error_m, 0.02)
