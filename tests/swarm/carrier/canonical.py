"""Commissioned carrier sequence through authenticated tools and canonical Outcomes."""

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


class CanonicalCarrierTest(unittest.IsolatedAsyncioTestCase):
    def retain(self, name, value):
        (self.evidence / name).write_text(json.dumps(value, indent=2) + "\n")

    async def invoke(self, adapter, name, arguments, *, unavailable=False):
        tool = next(t for t in adapter.tools() if t.name == name)

        async def call(selected, args):
            value = await selected.handler(
                ToolCall("carrier-fixture", "carrier-qualification", str(next(self.calls)), args)
            )
            self.transcript.append({"tool": selected.name, "arguments": args, "result": value})
            self.retain("public-tool-transcript.json", self.transcript)
            return value

        result = await call(tool, arguments)
        if result.get("error") == "HTTP_UNAVAILABLE" and not unavailable:
            mutation = name in {"request_assignment", "request_skill", "consent_cooperative"}
            key = result.get("operationKey")
            if mutation:
                self.assertIsNotNone(key, "uncertain mutation must retain its original key")
                tool = next(t for t in adapter.tools() if t.name == "retry_operation")
                arguments = {"idempotencyKey": key}
            for _ in range(8):
                await asyncio.sleep(1)
                result = await call(tool, arguments)
                if result.get("error") != "HTTP_UNAVAILABLE":
                    break
            if mutation and "result" in result:
                result = {"receipt": result["result"]["originalReceipt"], "operationKey": key}
        if not (unavailable and result.get("error") == "HTTP_UNAVAILABLE"):
            self.assertNotIn("error", result, result)
        return result

    async def context(self, adapter, role, task_name):
        index = self.roster.index(task_name)
        result = await self.invoke(
            adapter,
            "get_mission_context" if role == "supervisor" else "get_worker_context",
            {
                "afterTaskName": self.roster[index - 1] if index else "",
                "expectedMissionSequence": "0",
                "maxTasks": 1,
            },
        )
        tasks = result["context"]["tasks"]
        self.assertEqual(len(tasks), 1)
        self.assertEqual(tasks[0]["taskName"], task_name)
        return tasks[0]

    async def execute(self, backend, task_name, stage_name, robot_name, *, assign=False):
        self.assertLess(time.monotonic(), self.deadline, "original 1800-second session expired")
        supervisor = backend.mission_tools("supervisor")
        primary = backend.mission_tools("worker", robot_name=robot_name)
        if assign:
            task = await self.context(supervisor, "supervisor", task_name)
            skill = next(s for s in task["skills"] if s["stageName"] == stage_name)
            await self.invoke(
                supervisor,
                "request_assignment",
                {
                    "taskName": task_name,
                    "taskRevision": task["taskRevision"],
                    "robotRevision": skill["robotRevision"],
                    "robotId": skill["robotId"],
                },
            )
        task = await self.context(primary, "worker", task_name)
        skill = next(s for s in task["skills"] if s["stageName"] == stage_name)
        if stage_name:
            stage = next(s for s in task["stages"] if s["definition"]["stageName"] == stage_name)
            self.assertEqual(stage["status"], "READY")
            verified = {
                s["definition"]["stageName"] for s in task["stages"] if s["status"] == "VERIFIED"
            }
            self.assertTrue(set(stage["definition"]["requiredPredecessors"]).issubset(verified))
            self.assertFalse(stage["definition"]["completesTask"])
        if skill.get("partnerRobotId"):
            self.assertEqual(robot_name, "A1")
            peer = backend.mission_tools("worker", robot_name="C2")
            peer_task = await self.context(peer, "worker", task_name)
            peer_skill = next(s for s in peer_task["skills"] if s["stageName"] == stage_name)
            self.assertEqual(peer_skill["partnerRobotId"], skill["partnerRobotId"])
            await self.invoke(
                peer,
                "consent_cooperative",
                {
                    "taskName": task_name,
                    "stageName": stage_name,
                    "taskRevision": peer_task["taskRevision"],
                    "robotRevision": peer_skill["partnerRobotRevision"],
                    "primaryRobotId": peer_skill["robotId"],
                },
            )
            task = await self.context(primary, "worker", task_name)
            skill = next(s for s in task["skills"] if s["stageName"] == stage_name)
            self.assertTrue(skill["partnerConsentCurrent"])
        admitted = await self.invoke(
            primary,
            "request_skill",
            {
                "taskName": task_name,
                "stageName": stage_name,
                "taskRevision": task["taskRevision"],
                "robotRevision": skill["robotRevision"],
                "request": skill["request"],
            },
        )
        execution = admitted["receipt"]["executionId"]
        self.assertEqual(len(base64.b64decode(execution)), 16)
        print("admitted", task_name, stage_name, execution, flush=True)
        unavailable = 0
        while time.monotonic() < self.deadline:
            self.assertIsNone(backend.child.returncode, "canonical backend exited")
            result = await self.invoke(
                primary,
                "get_execution",
                {
                    "selector": {"executionId": execution},
                    "afterMissionSequence": "0",
                    "maxItems": 1,
                },
                unavailable=True,
            )
            if result.get("error") == "HTTP_UNAVAILABLE":
                unavailable += 1
                self.assertLessEqual(unavailable, 8, "original execution reads unavailable")
                await asyncio.sleep(1)
                continue
            summary = result["result"]["summary"]
            outcome = summary.get("latestOutcome")
            if outcome and outcome["verdict"] == "EFFECT_VERDICT_VERIFIED":
                break
            if outcome and summary.get("latestReport", {}).get("phase") in {
                "ADAPTER_PHASE_UNKNOWN",
                "ADAPTER_PHASE_FAILED",
                "ADAPTER_PHASE_STOPPED",
            }:
                self.fail("frozen carrier action ended uncertain: " + task_name + "/" + stage_name)
            await asyncio.sleep(2)
        else:
            self.fail("original session expired without canonical action completion")
        self.assertEqual(outcome["status"], "ACTION_OUTCOME_STATUS_SUCCEEDED")
        self.assertEqual(summary["decision"]["executionId"], execution)
        recovered = await self.invoke(
            primary, "retry_operation", {"idempotencyKey": admitted["operationKey"]}
        )
        self.assertEqual(recovered["result"]["originalReceipt"]["executionId"], execution)
        self.assertEqual(
            recovered["result"]["summary"]["latestOutcome"]["outcomeId"], outcome["outcomeId"]
        )
        self.completed.append(
            {"task_name": task_name, "stage_name": stage_name, "execution": result["result"]}
        )
        self.retain(
            "canonical-carrier-progress.json",
            {
                "completed": self.completed,
                "elapsed_seconds": time.monotonic() - self.started,
                "candidate_sha256": backend.native.candidate["candidate_sha256"],
                "goal_parent_count": 34,
                "requirement_count": 96,
                "installed_task_count": len(self.roster),
                "model_calls": 0,
                "live": False,
                "full_goal_acceptance": "NOT_RUN",
            },
        )
        print(
            "verified",
            task_name,
            stage_name,
            "elapsed",
            time.monotonic() - self.started,
            flush=True,
        )

    async def test_commissioned_carrier_has_only_actual_canonical_outcomes(self):
        from tools.swarm.prepare_carrier_material import (
            APPROACH_TASK,
            A1_STAGES,
            PARENT,
            SCENE_DIRECTORY,
            prepare_material,
        )

        self.evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        directory = Path(tempfile.mkdtemp(prefix="sw-canonical-carrier-", dir="/tmp")).resolve()
        (self.evidence / "private-fixture-path.txt").write_text(str(directory) + "\n")
        source = Path(SCENE_DIRECTORY)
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
        identity = new_identity("canonical-carrier-fixture", valid_for_seconds=1800)
        identity["native_variant"] = "construction-full"
        material = prepare_material(identity)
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
        self.assertEqual(len(definitions), 90)
        self.roster = sorted(definitions)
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
        self.calls, self.transcript, self.completed = itertools.count(), [], []
        self.started = time.monotonic()
        self.deadline = self.started + 1800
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
                await self.invoke(
                    supervisor, "accept_plan", {"idempotencyKey": proposal["operationKey"]}
                )
                self.assertEqual(A1_STAGES[-1], "install-floor")
                for index, stage_name in enumerate(A1_STAGES[:-1]):
                    if stage_name == "fork-place":
                        await self.execute(backend, APPROACH_TASK, "", "C2", assign=True)
                    await self.execute(backend, PARENT, stage_name, "A1", assign=index == 0)
                task = await self.context(supervisor, "supervisor", PARENT)
                self.assertEqual(task["state"], "TASK_STATE_RUNNING")
                self.assertEqual(len(self.completed), 8)
                final_stage = next(
                    s for s in task["stages"] if s["definition"]["stageName"] == "install-floor"
                )
                self.assertEqual(final_stage["status"], "READY")
                self.retain(
                    "canonical-carrier-result.json",
                    {
                        "candidate_sha256": native.candidate["candidate_sha256"],
                        "completed": self.completed,
                        "final_parent": task,
                        "goal_requirements_verified": [],
                        "model_calls": 0,
                        "live": False,
                        "full_goal_acceptance": "NOT_RUN",
                        "classification": "COMMISSIONED_ORIGINAL_PART",
                        "elapsed_seconds": time.monotonic() - self.started,
                    },
                )
