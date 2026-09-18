"""Runtime startup changes preserve the accepted original construction goal."""

import unittest


class CadImportTests(unittest.TestCase):
    def test_runtime_keeps_the_accepted_original_goal(self):
        from engram_swarm.cad import Design
        from engram_swarm.sim.construction import GOAL_SHA256

        design = Design.load_default(accepted_goal_sha256=GOAL_SHA256)
        self.assertEqual(design.goal_sha256, GOAL_SHA256)
        self.assertEqual(len(design.goal.requirements), 96)
