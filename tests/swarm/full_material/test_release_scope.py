"""Installed release scope is exact CAD identity, not robot or name heuristics."""

import unittest

from engram_swarm.sim import World
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, construction_service_components


class ReleaseScopeTests(unittest.TestCase):
    def test_old_full_stow_profiles_keep_global_behavior(self):
        from engram_swarm.sim.composition import (
            FULL_V6_PROFILE_SHA256,
            FULL_V7_PROFILE_SHA256,
            FULL_V8_PROFILE_SHA256,
        )

        for digest in (FULL_V6_PROFILE_SHA256, FULL_V7_PROFILE_SHA256, FULL_V8_PROFILE_SHA256):
            inputs = construction_service_components(bytes.fromhex(digest))
            self.assertTrue(inputs["stow_after_release"])
            self.assertNotIn("release_stow_part_names", inputs)

    def test_full_release_scope_excludes_battery_parts_and_is_checkpointed(self):
        inputs = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
        names = tuple(sorted(p.part.part_name for p in inputs["construction"].parts))
        self.assertEqual(len(names), 28)
        self.assertEqual(inputs["release_stow_part_names"], names)
        world = World("release-scope", **inputs)
        checkpoint = world._manipulation.checkpoint_state()
        self.assertEqual(checkpoint["release_stow_part_names"], list(names))
        self.assertEqual(
            checkpoint["release_profile"], "engram.swarm-demo/supported-release-stow-scoped.v3"
        )
        self.assertTrue(
            set(names).isdisjoint(world._energy.service_snapshot()["installed"].values())
        )

    def test_unknown_and_duplicate_scope_identities_are_refused(self):
        for names in (("not-a-declared-part",), ("rack-01.base", "rack-01.base")):
            inputs = construction_service_components(bytes.fromhex(FULL_PROFILE_SHA256))
            inputs["release_stow_part_names"] = names
            with self.subTest(names=names), self.assertRaisesRegex(ValueError, "RELEASE_SCOPE"):
                World("bad-release-scope", **inputs)


if __name__ == "__main__":
    unittest.main()
