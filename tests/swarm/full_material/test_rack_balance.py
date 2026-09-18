"""Immutable rack pickup balance and the original route/control acceptance bounds."""

import json
from pathlib import Path
import unittest

from engram_swarm.sim.composition import (
    FULL_V16_PROFILE_SHA256,
    construction_service_components,
    installed_full_routes,
)


class RackBalanceTests(unittest.TestCase):
    def test_new_tuple_scopes_balance_without_changing_original_route(self):
        new = construction_service_components(bytes.fromhex(FULL_V16_PROFILE_SHA256))
        self.assertEqual(new.get("pickup_lateral_targets"), (("rack-01.base", 0.25),))
        root = Path(__file__).resolve().parents[3]
        before = json.loads(
            (root / "demo/swarm/physics/construction-full-v15/routes.json").read_bytes()
        )
        after = installed_full_routes(FULL_V16_PROFILE_SHA256).copy()
        self.assertEqual(after.pop("pickup_lateral_targets"), {"rack-01.base": 0.25})
        self.assertEqual(after, before)
        self.assertTrue(new["loaded_settle_band_alignment"])
        self.assertTrue(new["loaded_stopped_target_settling"])
        self.assertEqual(
            new["pickup_clearance_part_names"], tuple(f"solar-0{i}.mast" for i in range(1, 5))
        )

    def test_existing_navigation_acquisition_is_explicit_for_v14_and_v16_only(self):
        from engram_swarm.sim import World
        from engram_swarm.sim.composition import FULL_V15_PROFILE_SHA256, NAVIGATION_PROFILE_SHA256
        from engram_swarm.sim.controllers import DriveController, MotionCommand
        from engram_swarm.sim.profiles import Zone

        for digest, inner in (
            (FULL_V15_PROFILE_SHA256, False),
            (NAVIGATION_PROFILE_SHA256, True),
            (FULL_V16_PROFILE_SHA256, True),
        ):
            with self.subTest(profile=digest):
                world = World(
                    "inner-acquisition-boundary",
                    **construction_service_components(bytes.fromhex(digest)),
                )
                sample = world.observe("A1")
                profile = world.profile
                zone = Zone(
                    "fixture-target",
                    sample.pose.x_m + 0.75 * profile.position_tolerance_m,
                    sample.pose.y_m,
                    sample.pose.yaw_rad,
                )
                controller = DriveController(
                    MotionCommand("fixture", "A1", "park", zone.name, 5000, 0.45), 0
                )
                controller.update(sample, zone, profile, 0)
                self.assertEqual(controller.linear_setpoint > 0, inner)
                if digest != FULL_V16_PROFILE_SHA256:
                    self.assertNotIn(
                        "pickup_lateral_targets",
                        construction_service_components(bytes.fromhex(digest)),
                    )
