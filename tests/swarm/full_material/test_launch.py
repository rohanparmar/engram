"""Compiled full material and actual owned startup, with no policy activation."""

import base64
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import stat
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.launch import new_identity, NativeRun, BackendRun
from tools.swarm.import_assets import import_assets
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
        self.assertEqual(len(config.skills), 744)
        self.assertEqual(len({r.binding.task_name for r in config.skills}), 89)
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


class FullRuntimeTests(unittest.IsolatedAsyncioTestCase):
    async def test_full_scene_binds_real_boot_and_provisions_scoped_context_without_activation(
        self,
    ):
        from engram_swarm.agents.codex import ToolCall

        root = Path(__file__).resolve().parents[3]
        source = root / "demo/swarm/assets/construction-full-worksite-v16"
        # Preserve owned synthetic inputs/diagnostics for failed admission audits.
        with tempfile.TemporaryDirectory(
            prefix="full-launch-", dir="/tmp", delete=False
        ) as directory:
            directory = Path(directory).resolve()
            print(f"private full-runtime fixture: {directory}", flush=True)
            settings = directory / "import.json"
            settings.write_text(
                json.dumps(
                    {
                        "workspace": str(directory / "cache"),
                        "scene_root": str(source),
                        "allow_dependency_download": False,
                        "max_asset_bytes": 16_000_000,
                        "max_total_asset_bytes": 20_000_000,
                        "max_scene_extent_m": 100,
                    }
                )
            )
            imported = import_assets(source / "scene-package.json", settings)
            workspace = directory / "run"
            workspace.mkdir(mode=0o700)
            identity = new_identity("full-launch-qualification", valid_for_seconds=3600)
            identity["native_variant"] = "construction-full"
            identity["installed_material"] = prepare_material(identity)
            binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
            async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as run:
                self.assertEqual(run.candidate["gateway_boot_id"], run.boot_id.hex())
                self.assertFalse(run.candidate["policy_activated"])
                self.assertEqual(run.candidate["model_calls"], 0)
                policy = wire.SimulationCedarPolicy.FromString(
                    base64.b64decode(run.candidate["cedar_policy_candidate"])
                )
                self.assertEqual(
                    policy.context_mapping_version, "engram-simulation-cedar-context-v6"
                )
                async with BackendRun(
                    run,
                    database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                    setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                ) as backend:
                    for robot in ("C1", "C2", "C3"):
                        for sensor in ("odometry", "lift.joints"):
                            journal = workspace / "observations" / robot / sensor
                            self.assertEqual(stat.S_IMODE(journal.stat().st_mode), 0o700)
                            self.assertTrue((journal / "binding.bin").is_file())
                    tools = backend.mission_tools("supervisor")
                    read = next(t for t in tools.tools() if t.name == "get_mission_context")
                    names, after, sequence = set(), "", "0"
                    for page in range(90):
                        response = await read.handler(
                            ToolCall(
                                "fixture",
                                "fixture",
                                f"context-{page}",
                                {
                                    "afterTaskName": after,
                                    "expectedMissionSequence": sequence,
                                    "maxTasks": 32,
                                },
                            )
                        )
                        self.assertIn("context", response, response)
                        context = response["context"]
                        self.assertLessEqual(
                            len(json.dumps(response, separators=(",", ":")).encode()), 8192
                        )
                        sequence = context["missionSequence"]
                        for task in context["tasks"]:
                            self.assertNotIn(task["taskName"], names)
                            names.add(task["taskName"])
                        if not context["hasMore"]:
                            break
                        self.assertNotEqual(context["nextTaskName"], after)
                        after = context["nextTaskName"]
                    self.assertEqual(len(names), 89)
                    self.assertFalse(backend.ready["policy_activated"])
                    self.assertIsNone(backend.child.returncode)


if __name__ == "__main__":
    unittest.main()
