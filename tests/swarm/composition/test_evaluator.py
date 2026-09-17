"""Construction inventory admits only the explicitly pinned physical service packs."""

import unittest

from engram_swarm.evaluator.native import NativeGoalEvaluator
from engram_swarm.sim.composition import MANIFEST_SHA256
from engram_swarm.sim.construction import GOAL_SHA256
from engram_swarm.sim.profiles import PhysicsError
from tests.swarm.composition.test_world import make_world
from tests.swarm.final_goal.test_native import goal_anchors


class CombinedEvaluatorTests(unittest.TestCase):
    def test_exact_pack_inventory_is_separate_from_construction_acceptance(self):
        world = make_world()
        with self.assertRaisesRegex(PhysicsError, "SERVICE_MANIFEST_MISMATCH"):
            NativeGoalEvaluator(
                world._model,
                world._construction,
                goal_anchors(),
                accepted_goal_sha256=GOAL_SHA256,
                service_manifest_sha256="0" * 64,
            )
        evaluator = NativeGoalEvaluator(
            world._model,
            world._construction,
            goal_anchors(),
            accepted_goal_sha256=GOAL_SHA256,
            service_manifest_sha256=MANIFEST_SHA256,
        )
        result = evaluator.sample(world._data)
        self.assertEqual(result.service_manifest_sha256, MANIFEST_SHA256)
        presence = [r for r in result.requirements if r.kind == "part-present"]
        self.assertEqual(len(presence), 28)
        self.assertTrue(all(r.status == "PASS" for r in presence))
        self.assertFalse(result.physical_checks_passed)
        self.assertEqual(result.operational_inspection, "NOT_EVALUATED")
        geometry = world._model.geom("pack-geom.pack-spare-1")
        original_body = int(geometry.bodyid[0])
        world._model.geom_bodyid[geometry.id] = world._model.body("part.pack-spare-2").id
        wrong_owner = evaluator.sample(world._data)
        self.assertTrue(
            all(r.status == "FAIL" for r in wrong_owner.requirements if r.kind == "part-present")
        )
        world._model.geom_bodyid[geometry.id] = original_body
        world._model.geom("pack-geom.pack-spare-1").size[0] *= 0.5
        changed = evaluator.sample(world._data)
        self.assertTrue(
            all(r.status == "FAIL" for r in changed.requirements if r.kind == "part-present")
        )


if __name__ == "__main__":
    unittest.main()
