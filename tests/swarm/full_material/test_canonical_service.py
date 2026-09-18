"""Full installed world -> authenticated tools -> signed canonical service outcome.

Only fresh synthetic identities and the harness-owned PostgreSQL instance are used.
No provider, operative policy, private state setter, or evaluator flag is used.
"""

import asyncio
import base64
from contextlib import AsyncExitStack
import itertools
import json
import os
from pathlib import Path
import tempfile
import time
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.codex import ToolCall
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import BackendRun, NativeRun, new_identity
from tools.swarm.prepare_construction import prepare_material

ROOT = Path(__file__).resolve().parents[3]


class CanonicalServiceScenario(unittest.IsolatedAsyncioTestCase):
    async def run_service(self, restart=None):
        # Preserve failed native state privately for diagnosis; publish only public receipts.
        directory = Path(tempfile.mkdtemp(prefix="sw-canonical-service-", dir="/tmp")).resolve()
        evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        (evidence / "private-fixture-path.txt").write_text(str(directory) + "\n")
        source = ROOT / "demo/swarm/assets/construction-full-worksite-v16"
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
        identity = new_identity("canonical-full-service-fixture", valid_for_seconds=3600)
        identity["native_variant"] = "construction-full"
        material = prepare_material(identity)
        identity["installed_material"] = material
        catalogue = wire.ConstructionPlanCatalogue.FromString(
            base64.b64decode(material["catalogue"])
        )
        nominal = wire.ConstructionPlanNominalInputs.FromString(
            base64.b64decode(material["nominal"])
        )
        self.assertEqual(len(catalogue.tasks), 34)
        self.assertEqual(len(catalogue.requirement_names), 96)
        definitions = {
            item.task_name: item for item in [*catalogue.tasks, *catalogue.ancillary_tasks]
        }
        qualifications = {item.task_name: item for item in nominal.task_qualifications}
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
        roster = sorted(definitions)
        previous = (
            roster[roster.index("service-battery") - 1] if roster.index("service-battery") else ""
        )
        workspace = directory / "run"
        workspace.mkdir(mode=0o700)
        binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        counter = itertools.count()
        transcript = []

        async def invoke(adapter, name, arguments, *, allow_read_timeout=False):
            call_id = "service-fixture-" + str(next(counter))
            tool = next(item for item in adapter.tools() if item.name == name)
            result = await tool.handler(
                ToolCall("service-fixture", "service-qualification", call_id, arguments)
            )
            transcript.append({"tool": name, "arguments": arguments, "result": result})
            (evidence / "public-tool-transcript.json").write_text(
                json.dumps(transcript, indent=2) + "\n"
            )
            if not (
                allow_read_timeout
                and name == "get_execution"
                and result.get("error") == "HTTP_UNAVAILABLE"
            ):
                self.assertNotIn("error", result, result)
            return result

        async def context(adapter, role):
            result = await invoke(
                adapter,
                "get_mission_context" if role == "supervisor" else "get_worker_context",
                {
                    "afterTaskName": previous,
                    "expectedMissionSequence": "0",
                    "maxTasks": 1,
                },
            )
            tasks = result["context"]["tasks"]
            self.assertEqual(len(tasks), 1)
            self.assertEqual(tasks[0]["taskName"], "service-battery")
            return tasks[0]

        started = time.monotonic()
        async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as native:
            self.assertFalse(native.candidate["policy_activated"])
            self.assertEqual(native.candidate["model_calls"], 0)
            # Exact synthetic test-only policy in the fresh isolated owned database.
            async with AsyncExitStack() as backends:
                backend = await backends.enter_async_context(
                    BackendRun(
                        native,
                        database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                        setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                        approved_policy_sha256=native.candidate["cedar_policy_sha256"],
                        live=False,
                    )
                )
                supervisor = backend.mission_tools("supervisor")
                primary = backend.mission_tools("worker", robot_name="S1")
                recipient = backend.mission_tools("worker", robot_name="C1")
                preview = await invoke(
                    supervisor, "propose_plan", {"expectedRevision": "0", "nodes": nodes}
                )
                self.assertFalse(preview["committed"])
                await invoke(supervisor, "accept_plan", {"idempotencyKey": preview["operationKey"]})
                task = await context(supervisor, "supervisor")
                skill = task["skills"][0]
                self.assertFalse(skill["partnerConsentCurrent"])
                await invoke(
                    supervisor,
                    "request_assignment",
                    {
                        "taskName": task["taskName"],
                        "taskRevision": task["taskRevision"],
                        "robotRevision": skill["robotRevision"],
                        "robotId": skill["robotId"],
                    },
                )
                task = await context(recipient, "worker")
                skill = task["skills"][0]
                await invoke(
                    recipient,
                    "consent_cooperative",
                    {
                        "taskName": task["taskName"],
                        "stageName": "",
                        "taskRevision": task["taskRevision"],
                        "robotRevision": skill["partnerRobotRevision"],
                        "primaryRobotId": skill["robotId"],
                    },
                )
                task = await context(primary, "worker")
                skill = task["skills"][0]
                self.assertTrue(skill["partnerConsentCurrent"])
                self.assertIn("batteryExchange", skill["request"])
                admitted = await invoke(
                    primary,
                    "request_skill",
                    {
                        "taskName": task["taskName"],
                        "stageName": "",
                        "taskRevision": task["taskRevision"],
                        "robotRevision": skill["robotRevision"],
                        "request": skill["request"],
                    },
                )
                execution = admitted["receipt"]["executionId"]
                self.assertEqual(len(base64.b64decode(execution)), 16)
                deadline = time.monotonic() + 660
                result = None
                restart_receipt = None
                unavailable_reads = 0
                while time.monotonic() < deadline:
                    self.assertIsNone(backend.child.returncode, "canonical backend exited")
                    result = await invoke(
                        primary,
                        "get_execution",
                        {
                            "selector": {"executionId": execution},
                            "afterMissionSequence": "0",
                            "maxItems": 1,
                        },
                        allow_read_timeout=True,
                    )
                    if result.get("error") == "HTTP_UNAVAILABLE":
                        unavailable_reads += 1
                        self.assertLessEqual(
                            unavailable_reads,
                            8,
                            "bounded original execution reads remained unavailable",
                        )
                        await asyncio.sleep(1)
                        continue
                    summary = result["result"]["summary"]
                    if (
                        restart is not None
                        and restart_receipt is None
                        and summary.get("latestReport", {}).get("phase") == "ADAPTER_PHASE_STARTED"
                    ):
                        restart_receipt, backend = await restart(
                            backend, result["result"], backends
                        )
                        supervisor = backend.mission_tools("supervisor")
                        primary = backend.mission_tools("worker", robot_name="S1")
                        continue
                    outcome = summary.get("latestOutcome")
                    if outcome and outcome["verdict"] == "EFFECT_VERDICT_VERIFIED":
                        break
                    await asyncio.sleep(2)
                else:
                    self.fail(
                        "service never reached canonical VERIFIED within its bounded fixture deadline"
                    )
                self.assertEqual(outcome["status"], "ACTION_OUTCOME_STATUS_SUCCEEDED")
                if restart is not None:
                    self.assertIsNotNone(
                        restart_receipt, "restart must occur during actual service"
                    )
                self.assertGreater(len(outcome["observationIds"]), 1)
                self.assertEqual(summary["decision"]["executionId"], execution)
                recovered = await invoke(
                    primary, "retry_operation", {"idempotencyKey": admitted["operationKey"]}
                )
                self.assertEqual(recovered["result"]["originalReceipt"]["executionId"], execution)
                self.assertEqual(
                    recovered["result"]["summary"]["latestOutcome"]["outcomeId"],
                    outcome["outcomeId"],
                )
                task = await context(supervisor, "supervisor")
                self.assertEqual(task["state"], "TASK_STATE_VERIFIED")
                (evidence / "canonical-service-result.json").write_text(
                    json.dumps(
                        {
                            "schema": "engram.swarm-demo/canonical-service-qualification.v1",
                            "tenant_id": identity["tenant_id"],
                            "mission_id": identity["mission_id"],
                            "candidate_sha256": native.candidate["candidate_sha256"],
                            "goal_parent_count": len(catalogue.tasks),
                            "requirement_count": len(catalogue.requirement_names),
                            "installed_task_count": len(definitions),
                            "model_calls": 0,
                            "live": False,
                            "elapsed_seconds": time.monotonic() - started,
                            "execution": result["result"],
                            "final_service_task": task,
                            "full_goal_acceptance": "NOT_RUN",
                            **({"restart": restart_receipt} if restart_receipt is not None else {}),
                        },
                        indent=2,
                    )
                    + "\n"
                )


class CanonicalServiceTest(CanonicalServiceScenario):
    async def test_original_full_world_service_has_canonical_verified_outcome(self):
        await self.run_service()


if __name__ == "__main__":
    unittest.main()
