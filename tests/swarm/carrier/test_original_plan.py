"""Freeze the full original-start catalogue through the authenticated plan owner."""

import base64
import itertools
import json
import os
from pathlib import Path
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import BackendRun, NativeRun, new_identity
from tools.swarm.prepare_full_carrier import SCENE_DIRECTORY, PROFILE_SHA256, V2_PROFILE_SHA256
from tools.swarm.prepare_full_carrier_material import prepare_material
from tests.swarm.carrier import canonical as test_canonical


@unittest.skipUnless(os.environ.get("ENGRAM_SWARM_TEST_URL"), "owned database required")
class OriginalCarrierPlanTest(unittest.IsolatedAsyncioTestCase):
    retain = test_canonical.CanonicalCarrierTest.retain
    invoke = test_canonical.CanonicalCarrierTest.invoke

    async def test_original_catalogue_is_frozen_without_physical_dispatch(self):
        self.evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        self.calls, self.transcript = itertools.count(), []
        directory = Path(tempfile.mkdtemp(prefix="sw-original-carrier-plan-", dir="/tmp")).resolve()
        (self.evidence / "private-fixture-path.txt").write_text(str(directory) + "\n")
        v2 = os.environ.get("ENGRAM_SWARM_FULL_CARRIER_V2") == "1"
        scene = (
            SCENE_DIRECTORY.with_name("construction-full-worksite-carrier-v2")
            if v2
            else SCENE_DIRECTORY
        )
        profile = V2_PROFILE_SHA256 if v2 else PROFILE_SHA256
        settings = directory / "import.json"
        settings.write_text(
            json.dumps(
                {
                    "workspace": str(directory / "cache"),
                    "scene_root": str(scene),
                    "allow_dependency_download": False,
                    "max_asset_bytes": 16_000_000,
                    "max_total_asset_bytes": 20_000_000,
                    "max_scene_extent_m": 100,
                }
            )
        )
        imported = import_assets(scene / "scene-package.json", settings)
        identity = new_identity("original-carrier-plan", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        material = prepare_material(identity, profile_sha256=profile)
        identity["installed_material"] = material
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        nominal = wire.ConstructionPlanNominalInputs.FromString(
            base64.b64decode(material["nominal"])
        )
        self.assertEqual((len(catalogue.tasks), len(catalogue.requirement_names)), (34, 96))
        definitions = {t.task_name: t for t in [*catalogue.tasks, *catalogue.ancillary_tasks]}
        qualifications = {q.task_name: q for q in nominal.task_qualifications}
        self.assertEqual(set(definitions), set(qualifications))
        nodes = [
            {
                "taskName": name,
                "dependsOn": list(task.required_predecessors),
                "preferredWorkerNames": list(
                    qualifications[name].allowed_combinations[0].worker_names
                ),
            }
            for name, task in sorted(definitions.items())
        ]
        workspace = directory / "run"
        workspace.mkdir(mode=0o700)
        binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as native:
            self.assertFalse(native.candidate["policy_activated"])
            self.assertEqual(native.candidate["model_calls"], 0)
            async with BackendRun(
                native,
                database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                approved_policy_sha256=native.candidate["cedar_policy_sha256"],
                live=False,
            ) as backend:
                supervisor = backend.mission_tools("supervisor")
                proposal = await self.invoke(
                    supervisor, "propose_plan", {"expectedRevision": "0", "nodes": nodes}
                )
                self.assertFalse(proposal["committed"])
                accepted = await self.invoke(
                    supervisor, "accept_plan", {"idempotencyKey": proposal["operationKey"]}
                )
                self.assertEqual(accepted["receipt"]["executionId"], "")
                self.assertIn(
                    {"aggregate": "plan", "revision": "1"}, accepted["receipt"]["revisions"]
                )
                self.retain(
                    "original-carrier-plan-result.json",
                    {
                        "task_count": len(nodes),
                        "profile_sha256": profile,
                        "accepted": accepted,
                        "goal_parent_count": 34,
                        "requirement_count": 96,
                        "physical_commands": 0,
                        "canonical_carrier_acceptance": "NOT_RUN",
                        "full_goal_acceptance": "NOT_RUN",
                        "model_calls": 0,
                        "live": False,
                    },
                )
