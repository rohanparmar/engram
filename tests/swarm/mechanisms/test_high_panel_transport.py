"""Full construction panel clearance under unchanged finite actuator/load bounds."""

import unittest
import hashlib
from pathlib import Path
from engram_swarm.sim.mechanisms import Mechanisms

from engram_swarm.controllers.manipulation import CooperativeManipulationCommand
from tests.swarm.mechanisms.test_loaded_transport import transport_world


class HighPanelTransportTests(unittest.TestCase):
    def test_original_panel_rises_above_installed_rail_before_loaded_motion(self):
        raw = (
            Path(__file__).resolve().parents[3] / "demo/swarm/robots/mechanisms-v4.json"
        ).read_bytes()
        world = transport_world(
            mechanisms=Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest()),
        )
        world.advance(500)
        world.submit_mechanism(
            CooperativeManipulationCommand(
                "pair", ("A1", "L1"), "pickup", "solar-01.panel", (0, 1), None, 30000
            )
        )
        for _ in range(300):
            world.advance(100)
            if world.mechanism_status("pair").phase in {"HELD", "UNKNOWN", "FAILED"}:
                break
        print("high panel pickup", world.mechanism_status("pair"), flush=True)
        self.assertEqual(world.mechanism_status("pair").phase, "HELD")
        pose = next(
            p.pose for p in world.presentation_poses() if p.body_name == "part.solar-01.panel"
        )
        self.assertGreater(pose.z_m, 1.15)
        self.assertLess(pose.z_m, 1.25)
        readings = world.cooperative_manipulation_observation(
            ("A1", "L1"), "solar-01.panel", ("solar-01.panel.grasp.0", "solar-01.panel.grasp.1")
        )
        for reading in readings:
            self.assertTrue(
                reading.grasp_connector_active and reading.grasp_connector_binding_valid
            )
            self.assertGreater(reading.tool_contact_force_n, 0.05)

    def test_high_panel_travels_original_complete_route_and_releases(self):
        from tests.swarm.mechanisms.test_transport_route import LoadedRouteTests

        raw = (
            Path(__file__).resolve().parents[3] / "demo/swarm/robots/mechanisms-v4.json"
        ).read_bytes()
        LoadedRouteTests().run_route(
            Mechanisms.load(raw, expected_sha256=hashlib.sha256(raw).hexdigest()), speed=0.1
        )
