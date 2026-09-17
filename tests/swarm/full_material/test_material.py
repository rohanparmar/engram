"""Offline complete construction material: exact sources, no physical effects."""

import base64
import hashlib
import json
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.launch import new_identity


class FullMaterialTests(unittest.TestCase):
    def test_all_original_parents_requirements_and_stock_are_preserved(self):
        from tools.swarm.prepare_construction import prepare_material
        from engram_swarm.sim.composition import FULL_PROFILE_SHA256

        identity = new_identity("offline-full-material", valid_for_seconds=3600)
        material = prepare_material(identity)
        self.assertEqual(material["schema_version"], "engram.swarm-demo/installed-run-material.v1")
        config = wire.GatewayInitialize.FromString(base64.b64decode(material["native_initialize"]))
        self.assertFalse(config.skills)
        self.assertEqual(config.source_profile_sha256.hex(), FULL_PROFILE_SHA256)
        self.assertEqual(len(config.robots), 7)
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        self.assertEqual(len(catalogue.tasks), 34)
        self.assertEqual(len(catalogue.requirement_names), 96)
        self.assertEqual(
            hashlib.sha256(base64.b64decode(material["goal_preimage"])).digest(),
            catalogue.goal_sha256,
        )
        self.assertEqual(
            hashlib.sha256(base64.b64decode(material["design_preimage"])).digest(),
            catalogue.design_sha256,
        )
        self.assertEqual(
            {t["task_name"] for t in material["tasks"]},
            {t.task_name for t in catalogue.tasks} | set(catalogue.ancillary_task_names),
        )
        self.assertIn("service-battery", catalogue.ancillary_task_names)
        self.assertTrue(any(n.startswith("approach-L1-") for n in catalogue.ancillary_task_names))
        bindings = [
            wire.SimulationSkillBinding.FromString(base64.b64decode(raw))
            for raw in material["skills"]
        ]
        for binding in bindings:
            if binding.task_name in catalogue.ancillary_task_names:
                self.assertFalse(binding.HasField("stage"))
        self.assertNotIn("seed", json.dumps(material))
        self.assertEqual(len(material["manifests"]), 7)
