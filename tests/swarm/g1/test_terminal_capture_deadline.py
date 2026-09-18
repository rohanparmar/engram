"""Actual delayed original replies cannot renew a terminal evidence deadline."""

import asyncio
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import tempfile
import time
import unittest
from unittest.mock import patch

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.codex import ToolCall
from engram_swarm.sim import transport
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import BackendRun, NativeRun, new_identity

ROOT = Path(__file__).resolve().parents[3]


class TerminalCaptureDeadlineTest(unittest.IsolatedAsyncioTestCase):
    async def test_delayed_original_observations_keep_unknown_and_cumulative_deadline(self):
        directory = Path(tempfile.mkdtemp(prefix="sw-capture-deadline-", dir="/tmp")).resolve()
        evidence = Path(os.environ["ENGRAM_SWARM_EVIDENCE_DIR"])
        (evidence / "private-runtime.root").write_text(str(directory) + "\n")
        source = ROOT / "demo/swarm/assets/authored-worksite-v1"
        settings = directory / "import.json"
        settings.write_text(
            json.dumps(
                dict(
                    workspace=str(directory / "cache"),
                    scene_root=str(source),
                    allow_dependency_download=False,
                    max_asset_bytes=16_000_000,
                    max_total_asset_bytes=20_000_000,
                    max_scene_extent_m=100,
                )
            )
        )
        imported = import_assets(source / "scene-package.json", settings)
        workspace = directory / "run"
        workspace.mkdir(mode=0o700)
        identity = new_identity("terminal-deadline-qualification", valid_for_seconds=3600)
        binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
        transcript, delayed, states = [], [], []
        fault_enabled = False
        original_send = transport._Server.send

        async def delayed_send(server, writer, request, session, secret, reply):
            if fault_enabled and reply.WhichOneof("result") == "observations":
                raw = reply.SerializeToString(deterministic=True)
                sample = reply.observations.observations[0]
                started = time.monotonic()
                await asyncio.sleep(0.12)
                self.assertEqual(reply.SerializeToString(deterministic=True), raw)
                delayed.append(
                    dict(
                        tick=sample.sample_time.tick,
                        execution_id=sample.execution_id.hex(),
                        original_sha256=hashlib.sha256(raw).hexdigest(),
                        delay_seconds=time.monotonic() - started,
                    )
                )
                (evidence / "delayed-original-replies.json").write_text(
                    json.dumps(delayed, indent=2) + "\n"
                )
            await original_send(server, writer, request, session, secret, reply)

        async def invoke(backend, role, name, arguments):
            adapter = backend.mission_tools(role)
            tool = next(item for item in adapter.tools() if item.name == name)
            result = await tool.handler(
                ToolCall("capture-deadline", "turn", f"call-{len(transcript)}", arguments)
            )
            transcript.append(dict(name=name, arguments=arguments, result=result))
            (evidence / "public-tool-transcript.json").write_text(
                json.dumps(transcript, indent=2) + "\n"
            )
            return result

        query = {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 16}
        with patch.object(transport._Server, "send", delayed_send):
            async with NativeRun(
                workspace, Path(imported["asset_root"]), binary, identity
            ) as native:
                backend = BackendRun(
                    native,
                    database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                    setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                    approved_policy_sha256=native.candidate["cedar_policy_sha256"],
                    live=False,
                )
                await backend.__aenter__()
                started = time.monotonic()
                returned = False
                try:
                    context = await invoke(backend, "supervisor", "get_mission_context", query)
                    task = context["context"]["tasks"][0]
                    assigned = await invoke(
                        backend,
                        "supervisor",
                        "request_assignment",
                        dict(
                            taskName=task["taskName"],
                            taskRevision=task["taskRevision"],
                            robotRevision=task["skills"][0]["robotRevision"],
                        ),
                    )
                    self.assertNotIn("error", assigned)
                    context = await invoke(backend, "worker", "get_worker_context", query)
                    task = context["context"]["tasks"][0]
                    accepted = await invoke(
                        backend,
                        "worker",
                        "request_skill",
                        dict(
                            taskName=task["taskName"],
                            taskRevision=task["taskRevision"],
                            robotRevision=task["skills"][0]["robotRevision"],
                            request=task["skills"][0]["request"],
                        ),
                    )
                    self.assertNotIn("error", accepted)
                    fault_enabled = True
                    while time.monotonic() - started < 80 and backend.child.returncode is None:
                        current = await invoke(backend, "supervisor", "get_mission_context", query)
                        if "context" in current:
                            state = current["context"]["tasks"][0]["state"]
                            states.append(state)
                            self.assertNotEqual(state, "TASK_STATE_VERIFIED", current)
                        await asyncio.sleep(0.5)
                    returned = backend.child.returncode is not None
                    elapsed = time.monotonic() - started
                    (evidence / "deadline-result.json").write_text(
                        json.dumps(
                            dict(
                                elapsed_seconds=elapsed,
                                exited=returned,
                                returncode=backend.child.returncode,
                                canonical_states=states,
                                delayed_reply_count=len(delayed),
                                original_execution_id=accepted["receipt"]["executionId"],
                                native_host_alive=not native.host.done(),
                            ),
                            indent=2,
                        )
                        + "\n"
                    )
                    self.assertTrue(
                        returned, "runtime exceeded original cumulative terminal evidence deadline"
                    )
                    self.assertLess(elapsed, 80)
                    self.assertNotEqual(backend.child.returncode, 0)
                    self.assertIn("TASK_STATE_OUTCOME_UNKNOWN", states)
                    self.assertGreater(len(delayed), 128)
                    journal_path = workspace / "native/gateway.sqlite3"
                    with sqlite3.connect(f"file:{journal_path}?mode=ro", uri=True) as journal:
                        reports = [
                            wire.AdapterReport.FromString(row[0])
                            for row in journal.execute(
                                "SELECT bytes FROM reports WHERE bytes IS NOT NULL ORDER BY cursor"
                            )
                        ]
                    self.assertTrue(any(r.phase == wire.ADAPTER_PHASE_COMPLETED for r in reports))
                    self.assertEqual(len({bytes(r.execution_id) for r in reports}), 1)
                    gaps = [
                        b["tick"] - a["tick"]
                        for a, b in zip(delayed, delayed[1:])
                        if a["execution_id"] == b["execution_id"]
                    ]
                    self.assertTrue(gaps and all(gap > 50 for gap in gaps), gaps)
                finally:
                    await backend.__aexit__(None, None, None)
                errors = b"".join(p.read_bytes() for p in workspace.glob("backend-*.stderr"))
                self.assertIn(b"terminal evidence timeout", errors)
