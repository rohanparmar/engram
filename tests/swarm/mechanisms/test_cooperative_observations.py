"""Joint custody readings expose both physical grasps, including a lost peer."""

import unittest

from engram_swarm.controllers.manipulation import CooperativeManipulationCommand
from tests.swarm.mechanisms.test_cooperative import world


class CooperativeObservationTests(unittest.TestCase):
    def test_both_observed_grasps_are_required_for_a_valid_joint_binding(self):
        native = world()
        names = ("A1", "L1")
        grasps = ("solar-01.panel.grasp.0", "solar-01.panel.grasp.1")
        readings = native.cooperative_manipulation_observation(names, "solar-01.panel", grasps)
        self.assertEqual(len(readings), 2)
        self.assertTrue(all(r.grasp_connector_binding_valid for r in readings))
        self.assertFalse(any(r.grasp_connector_active for r in readings))
        native.advance(500)
        native.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", names, "pickup", "solar-01.panel", (0, 1), None, 14000
            )
        )
        for _ in range(140):
            native.advance(100)
            if native.mechanism_status("pair").phase in {"HELD", "FAILED", "UNKNOWN"}:
                break
        self.assertEqual(native.mechanism_status("pair").phase, "HELD")
        readings = native.cooperative_manipulation_observation(names, "solar-01.panel", grasps)
        for reading in readings:
            self.assertTrue(reading.grasp_connector_binding_valid)
            self.assertTrue(reading.grasp_connector_active)
            self.assertGreater(reading.grasp_connector_force_n, 40)
            self.assertGreaterEqual(reading.tool_contact_force_n, 0.05)
            self.assertFalse(reading.physical_effect_verified)
        # Explicit physical fault injection; a one-sided equality is never joint custody.
        native._data.eq_active[native._model.equality("lift-connector.A1.solar-01.panel.0").id] = 0
        native.advance()
        readings = native.cooperative_manipulation_observation(names, "solar-01.panel", grasps)
        self.assertFalse(any(r.grasp_connector_binding_valid for r in readings))
        self.assertEqual(native.mechanism_status("pair").phase, "UNKNOWN")
