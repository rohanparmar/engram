"""Original first construction parent through authenticated tools and canonical outcomes.

Only fresh synthetic identities and the harness-owned PostgreSQL instance are used.
No provider, operative policy, private state setter, or evaluator flag is used.
"""

import asyncio
import base64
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
from tools.swarm.prepare_construction import prepare_material, installed_full_routes
from engram_swarm.sim.composition import FULL_PROFILE_SHA256, NAVIGATION_PROFILE_SHA256

ROOT = Path(__file__).resolve().parents[3]


class CanonicalFirstParentTest(unittest.IsolatedAsyncioTestCase):
    async def test_original_first_parent_has_only_actual_canonical_stage_outcomes(self):
        # Preserve failed native state privately for diagnosis; publish only public receipts.
        directory = Path(
            tempfile.mkdtemp(prefix="sw-canonical-first-parent-", dir="/tmp")
        ).resolve()
        evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        (evidence / "private-fixture-path.txt").write_text(str(directory) + "\n")
        navigation_v14 = os.environ.get("ENGRAM_SWARM_NAVIGATION_V14", "0") == "1"
        profile_digest = NAVIGATION_PROFILE_SHA256 if navigation_v14 else FULL_PROFILE_SHA256
        scene_name = (
            "construction-full-worksite-v14" if navigation_v14 else "construction-full-worksite-v16"
        )
        source = ROOT / "demo/swarm/assets" / scene_name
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
        identity = new_identity("canonical-first-parent-fixture", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        material = prepare_material(identity, profile_sha256=profile_digest)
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
        previous = roster[roster.index("rack-01.base") - 1] if roster.index("rack-01.base") else ""
        workspace = directory / "run"
        workspace.mkdir(mode=0o700)
        binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        counter = itertools.count()
        transcript = []

        async def invoke(adapter, name, arguments, *, allow_read_timeout=False):
            call_id = "first-parent-fixture-" + str(next(counter))
            tool = next(item for item in adapter.tools() if item.name == name)
            result = await tool.handler(
                ToolCall("first-parent-fixture", "first-parent-qualification", call_id, arguments)
            )
            transcript.append({"tool": name, "arguments": arguments, "result": result})
            (evidence / "public-tool-transcript.json").write_text(
                json.dumps(transcript, indent=2) + "\n"
            )
            if result.get("error") == "HTTP_UNAVAILABLE" and name in {
                "retry_operation",
                "get_worker_context",
                "get_mission_context",
            }:
                for _ in range(8):
                    await asyncio.sleep(1)
                    result = await tool.handler(
                        ToolCall(
                            "first-parent-fixture",
                            "first-parent-qualification",
                            "first-parent-read-retry-" + str(next(counter)),
                            arguments,
                        )
                    )
                    transcript.append({"tool": name, "arguments": arguments, "result": result})
                    (evidence / "public-tool-transcript.json").write_text(
                        json.dumps(transcript, indent=2) + "\n"
                    )
                    if result.get("error") != "HTTP_UNAVAILABLE":
                        break
            if result.get("error") == "HTTP_UNAVAILABLE" and name in {
                "request_assignment",
                "request_skill",
            }:
                key = result["operationKey"]
                retry = next(item for item in adapter.tools() if item.name == "retry_operation")
                for _ in range(8):
                    await asyncio.sleep(1)
                    result = await retry.handler(
                        ToolCall(
                            "first-parent-fixture",
                            "first-parent-qualification",
                            "first-parent-retry-" + str(next(counter)),
                            {"idempotencyKey": key},
                        )
                    )
                    transcript.append(
                        {
                            "tool": "retry_operation",
                            "arguments": {"idempotencyKey": key},
                            "result": result,
                        }
                    )
                    (evidence / "public-tool-transcript.json").write_text(
                        json.dumps(transcript, indent=2) + "\n"
                    )
                    if result.get("error") != "HTTP_UNAVAILABLE":
                        break
                if "result" in result:
                    result = {"receipt": result["result"]["originalReceipt"], "operationKey": key}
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
            self.assertEqual(tasks[0]["taskName"], "rack-01.base")
            return tasks[0]

        plan = next(
            p
            for p in installed_full_routes(profile_digest)["parents"]
            if p["task_name"] == "rack-01.base"
        )
        self.assertEqual(plan["required_predecessors"], [])
        self.assertEqual(len(plan["stages"]), 24)
        completed = []
        started = time.monotonic()
        deadline = started + 1800
        async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as native:
            self.assertFalse(native.candidate["policy_activated"])
            self.assertEqual(native.candidate["model_calls"], 0)
            # Exact synthetic test-only policy in the fresh isolated owned database.
            async with BackendRun(
                native,
                database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                approved_policy_sha256=native.candidate["cedar_policy_sha256"],
                live=False,
            ) as backend:
                supervisor = backend.mission_tools("supervisor")
                primary = backend.mission_tools("worker", robot_name="A1")
                preview = await invoke(
                    supervisor, "propose_plan", {"expectedRevision": "0", "nodes": nodes}
                )
                self.assertFalse(preview["committed"])
                await invoke(supervisor, "accept_plan", {"idempotencyKey": preview["operationKey"]})
                task = await context(supervisor, "supervisor")
                skill = task["skills"][0]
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
                for expected in plan["stages"]:
                    self.assertLess(
                        time.monotonic(), deadline, "original 1800-second session expired"
                    )
                    task = await context(primary, "worker")
                    stage = next(
                        s
                        for s in task["stages"]
                        if s["definition"]["stageName"] == expected["stage_name"]
                    )
                    self.assertEqual(stage["status"], "READY")
                    verified = {
                        s["definition"]["stageName"]
                        for s in task["stages"]
                        if s["status"] == "VERIFIED"
                    }
                    self.assertTrue(
                        set(stage["definition"]["requiredPredecessors"]).issubset(verified)
                    )
                    skill = next(
                        s for s in task["skills"] if s["stageName"] == expected["stage_name"]
                    )
                    admitted = await invoke(
                        primary,
                        "request_skill",
                        {
                            "taskName": task["taskName"],
                            "stageName": expected["stage_name"],
                            "taskRevision": task["taskRevision"],
                            "robotRevision": skill["robotRevision"],
                            "request": skill["request"],
                        },
                    )
                    execution = admitted["receipt"]["executionId"]
                    print("admitted", expected["stage_name"], execution, flush=True)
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
                                unavailable_reads, 8, "original execution reads unavailable"
                            )
                            await asyncio.sleep(1)
                            continue
                        summary = result["result"]["summary"]
                        outcome = summary.get("latestOutcome")
                        if outcome and outcome["verdict"] == "EFFECT_VERDICT_VERIFIED":
                            break
                        report = summary.get("latestReport", {})
                        if outcome and report.get("phase") in {
                            "ADAPTER_PHASE_UNKNOWN",
                            "ADAPTER_PHASE_FAILED",
                            "ADAPTER_PHASE_STOPPED",
                        }:
                            self.fail("frozen stage ended uncertain: " + expected["stage_name"])
                        await asyncio.sleep(2)
                    else:
                        self.fail(
                            "original 1800-second session expired without canonical stage completion"
                        )
                    self.assertEqual(outcome["status"], "ACTION_OUTCOME_STATUS_SUCCEEDED")
                    self.assertEqual(summary["decision"]["executionId"], execution)
                    recovered = await invoke(
                        primary, "retry_operation", {"idempotencyKey": admitted["operationKey"]}
                    )
                    self.assertEqual(
                        recovered["result"]["originalReceipt"]["executionId"], execution
                    )
                    self.assertEqual(
                        recovered["result"]["summary"]["latestOutcome"]["outcomeId"],
                        outcome["outcomeId"],
                    )
                    completed.append(
                        {"stage_name": expected["stage_name"], "execution": result["result"]}
                    )
                    (evidence / "canonical-first-parent-progress.json").write_text(
                        json.dumps(
                            {
                                "schema": "engram.swarm-demo/canonical-first-parent-progress.v1",
                                "source_profile": scene_name,
                                "candidate_sha256": native.candidate["candidate_sha256"],
                                "goal_parent_count": len(catalogue.tasks),
                                "requirement_count": len(catalogue.requirement_names),
                                "installed_task_count": len(definitions),
                                "stage_count": 24,
                                "completed": completed,
                                "elapsed_seconds": time.monotonic() - started,
                                "model_calls": 0,
                                "live": False,
                                "full_goal_acceptance": "NOT_RUN",
                            },
                            indent=2,
                        )
                        + "\n"
                    )
                    print(
                        "verified",
                        expected["stage_name"],
                        "elapsed",
                        time.monotonic() - started,
                        flush=True,
                    )
                task = await context(supervisor, "supervisor")
                self.assertEqual(task["state"], "TASK_STATE_VERIFIED")
                self.assertEqual(len(completed), 24)
                (evidence / "canonical-first-parent-result.json").write_text(
                    json.dumps(
                        {
                            "schema": "engram.swarm-demo/canonical-first-parent-qualification.v1",
                            "candidate_sha256": native.candidate["candidate_sha256"],
                            "final_task": task,
                            "actual_requirement_names": plan["requirement_names"],
                            "stage_count": len(completed),
                            "elapsed_seconds": time.monotonic() - started,
                            "full_goal_acceptance": "NOT_RUN",
                        },
                        indent=2,
                    )
                    + "\n"
                )


if __name__ == "__main__":
    unittest.main()
