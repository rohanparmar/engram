"""Real API replacement retains one native world, mission and accepted execution."""

import asyncio
import json
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.codex import ToolCall
from engram_swarm.sim.gateway_wire import uuid7
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import BackendRun, NativeRun, new_identity
from tests.swarm.g1.restart_database import restart_owned_database

ROOT = Path(__file__).resolve().parents[3]


class GenerationRestartTest(unittest.IsolatedAsyncioTestCase):
    async def test_fresh_process_fences_old_generation_and_reconciles_original_execution(self):
        directory = Path(tempfile.mkdtemp(prefix="sw-restart-", dir="/tmp")).resolve()
        evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        (evidence / "private-runtime.root").write_text(str(directory) + "\n")
        source = ROOT / "demo/swarm/assets/authored-worksite-v1"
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
        identity = new_identity("runtime-generation-qualification", valid_for_seconds=3600)
        binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        transcript = []

        async def invoke(backend, role, name, arguments):
            adapter = backend.mission_tools(role)
            tool = next(item for item in adapter.tools() if item.name == name)
            result = await tool.handler(
                ToolCall("restart-fixture", "turn", f"call-{len(transcript)}", arguments)
            )
            transcript.append({"name": name, "arguments": arguments, "result": result})
            (evidence / "public-tool-transcript.json").write_text(
                json.dumps(transcript, indent=2) + "\n"
            )
            self.assertNotIn("error", result, result)
            return result

        query = {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 16}
        async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as native:
            options = dict(
                database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                approved_policy_sha256=native.candidate["cedar_policy_sha256"],
                live=False,
            )
            original = BackendRun(native, **options)
            await original.__aenter__()
            try:
                before = await invoke(original, "supervisor", "get_mission_context", query)
                task = before["context"]["tasks"][0]
                await invoke(
                    original,
                    "supervisor",
                    "request_assignment",
                    {
                        "taskName": task["taskName"],
                        "taskRevision": task["taskRevision"],
                        "robotRevision": task["skills"][0]["robotRevision"],
                    },
                )
                assigned = await invoke(original, "worker", "get_worker_context", query)
                task = assigned["context"]["tasks"][0]
                admitted = await invoke(
                    original,
                    "worker",
                    "request_skill",
                    {
                        "taskName": task["taskName"],
                        "taskRevision": task["taskRevision"],
                        "robotRevision": task["skills"][0]["robotRevision"],
                        "request": task["skills"][0]["request"],
                    },
                )
                # Wait for native acceptance, not just the canonical request.
                journal_path = workspace / "native/gateway.sqlite3"
                async with asyncio.timeout(10):
                    while True:
                        with sqlite3.connect(f"file:{journal_path}?mode=ro", uri=True) as journal:
                            reports = [
                                wire.AdapterReport.FromString(row[0])
                                for row in journal.execute(
                                    "SELECT bytes FROM reports WHERE bytes IS NOT NULL ORDER BY cursor"
                                )
                            ]
                        if reports:
                            break
                        await asyncio.sleep(0.02)
                original_execution = bytes(reports[0].execution_id)
                old_pid = original.child.pid
                original.child.kill()
                await asyncio.wait_for(original.child.wait(), 5)
                self.assertEqual(original.child.returncode, -9)
            finally:
                await original.__aexit__(None, None, None)
            self.assertFalse(native.host.done())
            await asyncio.to_thread(restart_owned_database, evidence)
            self.assertFalse(native.host.done())
            transition = {"transition_id": str(uuid7()), "expected_generation": 1}
            async with BackendRun(native, restart=transition, **options) as replacement:
                self.assertNotEqual(replacement.child.pid, old_pid)
                current = await invoke(replacement, "supervisor", "get_mission_context", query)
                self.assertEqual(current["context"]["coordinatorGeneration"], "2")
                async with asyncio.timeout(25):
                    while current["context"]["tasks"][0]["state"] != "TASK_STATE_VERIFIED":
                        await asyncio.sleep(0.5)
                        current = await invoke(
                            replacement, "supervisor", "get_mission_context", query
                        )
                recovered = await invoke(
                    replacement,
                    "worker",
                    "retry_operation",
                    {"idempotencyKey": admitted["operationKey"]},
                )
                self.assertEqual(
                    recovered["result"]["originalReceipt"]["executionId"],
                    admitted["receipt"]["executionId"],
                )
                self.assertEqual(replacement.ready["coordinator_generation"], 2)
                self.assertEqual(
                    replacement.ready["candidate_sha256"], native.candidate["candidate_sha256"]
                )
            # A fresh process retries the same durable transition after a lost reply.
            async with BackendRun(native, restart=transition, **options) as repeated:
                current = await invoke(repeated, "supervisor", "get_mission_context", query)
                self.assertEqual(current["context"]["coordinatorGeneration"], "2")
                self.assertEqual(current["context"]["tasks"][0]["state"], "TASK_STATE_VERIFIED")
            with sqlite3.connect(f"file:{journal_path}?mode=ro", uri=True) as journal:
                reports = [
                    wire.AdapterReport.FromString(row[0])
                    for row in journal.execute(
                        "SELECT bytes FROM reports WHERE bytes IS NOT NULL ORDER BY cursor"
                    )
                ]
                generation, pending = journal.execute(
                    "SELECT generation,pending FROM generation_authority"
                ).fetchone()
                transitions = journal.execute(
                    "SELECT count(*) FROM generation_transitions"
                ).fetchone()[0]
            self.assertEqual(
                {bytes(report.execution_id) for report in reports}, {original_execution}
            )
            self.assertEqual((generation, bytes(pending), transitions), ("2", b"", 1))
            (evidence / "restart-result.json").write_text(
                json.dumps(
                    {
                        "old_pid": old_pid,
                        "original_execution_id": original_execution.hex(),
                        "native_boot_id": native.boot_id.hex(),
                        "coordinator_generation": 2,
                        "native_transitions": transitions,
                        "model_calls": 0,
                        "canonical_context": current,
                    },
                    indent=2,
                )
                + "\n"
            )
