"""A real grasp must settle before canonical custody can be verified."""

import unittest

from engram_swarm.controllers.manipulation import ManipulationCommand
from tests.swarm.manipulation.fixture import commissioned_world


class HeldStabilityTests(unittest.TestCase):
    def test_actual_held_mast_provides_two_seconds_of_observed_stability(self):
        world = commissioned_world()
        world.advance(500)
        world.submit_mechanism(
            ManipulationCommand("hold-stability", "A1", "pickup", "solar-01.mast", 0, None, 30000)
        )
        for _ in range(300):
            world.advance(100)
            if world.mechanism_status("hold-stability").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        self.assertEqual(world.mechanism_status("hold-stability").phase, "HELD")
        consecutive = longest = 0
        maxima = [0.0, 0.0]
        minimum_contact = float("inf")
        for _ in range(3000):
            world.advance(1)
            sample = world.manipulation_observation("A1", "solar-01.mast", "solar-01.mast.grasp.0")
            acceptable = (
                sample.grasp_connector_active
                and sample.grasp_connector_binding_valid
                and 3.0769632 * 9.81 * 0.5 <= sample.grasp_connector_force_n <= 200.0
                and 0.05 <= sample.tool_contact_force_n <= 200.0
                and sample.support_force_n < 3.0769632 * 9.81 * 0.1
                and not sample.support_connector_active
                and sample.position_error_m <= 0.02
                and sample.orientation_error_rad <= 0.05235987755982989
                and sample.part_speed_m_s <= 0.02
                and sample.relative_speed_m_s <= 0.02
                and sample.part_angular_speed_rad_s <= 0.02
                and sample.relative_angular_speed_rad_s <= 0.02
                and not sample.support_observed
            )
            minimum_contact = min(minimum_contact, sample.tool_contact_force_n)
            consecutive = consecutive + 1 if acceptable else 0
            longest = max(longest, consecutive)
            maxima[0] = max(maxima[0], sample.part_angular_speed_rad_s)
            maxima[1] = max(maxima[1], sample.relative_angular_speed_rad_s)
        print(
            "held stability",
            {
                "longest_observed_ticks": longest,
                "angular_max_rad_s": maxima,
                "minimum_contact_n": minimum_contact,
            },
        )
        self.assertGreaterEqual(longest, 1000)
        self.assertFalse(sample.physical_effect_verified)
