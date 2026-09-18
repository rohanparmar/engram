"""Versioned loaded settling changes control mode, not final acceptance bounds."""

import json
import unittest
from engram_swarm.sim.composition import (
    FULL_V15_PROFILE_SHA256,
    FULL_V13_PROFILE_SHA256,
    construction_service_components,
    installed_full_routes,
    INSTALLED_TUPLES,
)


class StoppedTargetSettlingTests(unittest.TestCase):
    def test_only_new_tuple_enables_stopped_target_mode_and_preserves_authored_route(self):
        old = construction_service_components(bytes.fromhex(FULL_V13_PROFILE_SHA256))
        new = construction_service_components(bytes.fromhex(FULL_V15_PROFILE_SHA256))
        self.assertFalse(old["loaded_stopped_target_settling"])
        self.assertTrue(new["loaded_stopped_target_settling"])
        before = installed_full_routes(FULL_V13_PROFILE_SHA256)
        after = installed_full_routes(FULL_V15_PROFILE_SHA256)
        self.assertTrue(after.pop("loaded_stopped_target_settling"))
        self.assertEqual(after, before)
        profiles = []
        for key in (FULL_V13_PROFILE_SHA256, FULL_V15_PROFILE_SHA256):
            profile = json.loads((INSTALLED_TUPLES[key][0] / "profile.json").read_bytes())
            profile.pop("profile_id")
            profiles.append(profile)
        self.assertEqual(*profiles)
