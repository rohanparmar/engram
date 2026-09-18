"""Exact solar-base pickup balance opt-in retains all original routes and bounds."""

import json
from pathlib import Path
import unittest

from engram_swarm.sim.composition import (
    FULL_PROFILE_SHA256,
    construction_service_components,
    installed_full_routes,
)


class SolarBaseBalanceTests(unittest.TestCase):
    def test_v18_adds_only_four_original_solar_base_targets(self):
        components = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        expected = {
            "rack-01.base": 0.25,
            "rack-02.base": 0.25,
            **{f"solar-{n:02d}.base": 0.35 for n in range(1, 5)},
        }
        self.assertEqual(dict(components["pickup_lateral_targets"]), expected)
        root = Path(__file__).resolve().parents[3]
        old = json.loads(
            (root / "demo/swarm/physics/construction-full-v17/routes.json").read_bytes()
        )
        new = installed_full_routes(FULL_PROFILE_SHA256).copy()
        self.assertEqual(new.pop("pickup_lateral_targets"), expected)
        self.assertEqual(
            old.pop("pickup_lateral_targets"), {"rack-01.base": 0.25, "rack-02.base": 0.25}
        )
        self.assertEqual(new, old)
        prior = json.loads(
            (root / "demo/swarm/physics/construction-full-v17/profile.json").read_bytes()
        )
        current = json.loads(
            (root / "demo/swarm/physics/construction-full-v18/profile.json").read_bytes()
        )
        prior.pop("profile_id")
        current.pop("profile_id")
        self.assertEqual(current, prior)
        self.assertTrue(components["loaded_settle_band_alignment"])
        self.assertTrue(components["loaded_stopped_target_settling"])
