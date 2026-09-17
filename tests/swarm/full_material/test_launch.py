"""Compiled offline constructor: complete declared goal, no host or authority."""

import base64
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.launch import new_identity
from tools.swarm.prepare_construction import prepare_material


class InstalledLaunchTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        cls.identity = new_identity("full-offline-constructor", valid_for_seconds=3600)
        cls.identity["native_variant"] = "construction-full"
        cls.identity["installed_material"] = prepare_material(cls.identity)

    def prepare(self, identity):
        return subprocess.run(
            [str(self.binary), "prepare"],
            input=json.dumps(identity).encode(),
            capture_output=True,
            timeout=20,
            check=False,
        )

    def test_compiled_preparation_derives_all_participant_bindings_without_authority(self):
        result = self.prepare(self.identity)
        self.assertEqual(result.returncode, 0, result.stderr.decode())
        public = json.loads(result.stdout)
        raw = base64.b64decode(public["native_initialize"], validate=True)
        self.assertEqual(public["configuration_sha256"], hashlib.sha256(raw).hexdigest())
        config = wire.GatewayInitialize.FromString(raw)
        self.assertEqual(len(config.skills), 560)
        self.assertEqual(len({r.binding.task_name for r in config.skills}), 69)
        self.assertEqual(config.execution_profile_version, "engram.swarm-demo/execution-profile.v6")
        self.assertEqual(len(config.robots), 7)
        for rule in config.skills:
            binding = rule.binding
            self.assertEqual(len(binding.manifest_sha256), 32)
            self.assertEqual(len(binding.binding_sha256), 32)
            self.assertEqual(binding.manifest_activation_generation, 1)
            if binding.HasField("cooperative"):
                self.assertEqual(len(binding.cooperative.partner_manifest_sha256), 32)
            if binding.HasField("service"):
                self.assertEqual(len(binding.service.recipient_manifest_sha256), 32)
        for source in [
            self.identity["source"],
            self.identity["driver"],
            self.identity["verifier"],
            *[r["sensor"] for r in self.identity["robots"]],
        ]:
            self.assertNotIn(base64.b64encode(bytes(source["seed"])), result.stdout)
        self.assertNotIn("gateway_boot_id", public)

    def test_changed_goal_and_prepopulated_recipient_authority_refuse_before_host(self):
        changed = copy.deepcopy(self.identity)
        changed["installed_material"]["goal_preimage"] = base64.b64encode(b"{}").decode()
        result = self.prepare(changed)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"complete original construction goal", result.stderr)
        changed = copy.deepcopy(self.identity)
        skills = changed["installed_material"]["skills"]
        for index, raw in enumerate(skills):
            binding = wire.SimulationSkillBinding.FromString(base64.b64decode(raw))
            if binding.HasField("service"):
                binding.service.recipient_manifest_sha256 = b"x" * 32
                skills[index] = base64.b64encode(
                    binding.SerializeToString(deterministic=True)
                ).decode()
                break
        result = self.prepare(changed)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"installed service participant provenance", result.stderr)


if __name__ == "__main__":
    unittest.main()
