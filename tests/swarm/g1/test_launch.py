"""Actual compiled launcher and authored MuJoCo host, with no model or dispatch."""

import asyncio
import base64
from contextlib import AsyncExitStack
import hashlib
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm.import_assets import import_assets
from tools.swarm.launch import (
    BackendRun,
    BrowserRun,
    LaunchError,
    NativeRun,
    new_identity,
    private_document,
)

ROOT = Path(__file__).resolve().parents[3]


class CompiledPipeTest(unittest.TestCase):
    def test_large_private_exchange_drains_output_and_reaps_overflow(self):
        # An outer process deadline catches cleanup deadlocks as well as timeouts.
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            child = root / "compiled.py"
            child.write_text(
                "import json,sys,time,os\nfrom pathlib import Path\n"
                "request=json.load(sys.stdin)\n"
                "Path(sys.argv[0]+'.pid').write_text(str(os.getpid()))\n"
                "if request.get('wait'):\n"
                " while True: time.sleep(1)\n"
                "if request.get('overflow'):\n"
                " while True: sys.stdout.write('x'*65536); sys.stdout.flush()\n"
                "else: print(json.dumps({'payload':'x'*request.get('size',950000)}))\n"
            )
            probe = root / "probe.py"
            probe.write_text(
                "import asyncio,sys,os\nfrom pathlib import Path\n"
                "from tools.swarm.launch import run_cli,LaunchError\n"
                "async def main():\n"
                " binary=Path(sys.executable).resolve()\n"
                " result=await run_cli(binary,sys.argv[1],{'native_variant':'construction-full','input':'i'*600000})\n"
                " assert len(result['payload'])==950000\n"
                " result=await run_cli(binary,sys.argv[1],{'native_variant':'construction-full','size':1500000})\n"
                " assert len(result['payload'])==1500000\n"
                " try: await run_cli(binary,sys.argv[1],{'size':1500000})\n"
                " except LaunchError as error: assert str(error)=='COMPILED_LAUNCHER_REFUSED'\n"
                " else: raise AssertionError('legacy output limit widened')\n"
                " try: await run_cli(binary,sys.argv[1],{'native_variant':'construction-full','overflow':True})\n"
                " except LaunchError as error: assert str(error)=='COMPILED_LAUNCHER_REFUSED'\n"
                " else: raise AssertionError('full output overflow accepted')\n"
                " try: await run_cli(binary,sys.argv[1],{'overflow':True})\n"
                " except LaunchError as error: assert str(error)=='COMPILED_LAUNCHER_REFUSED'\n"
                " else: raise AssertionError('overflow accepted')\n"
                " pid=Path(sys.argv[1]+'.pid')\n"
                " try: os.kill(int(pid.read_text()),0)\n"
                " except ProcessLookupError: pass\n"
                " else: raise AssertionError('overflow child survived')\n"
                " pid.unlink()\n"
                " task=asyncio.create_task(run_cli(binary,sys.argv[1],{'wait':True}))\n"
                " while not pid.exists(): await asyncio.sleep(.01)\n"
                " task.cancel()\n"
                " try: await task\n"
                " except asyncio.CancelledError: pass\n"
                " else: raise AssertionError('cancellation swallowed')\n"
                " try: os.kill(int(pid.read_text()),0)\n"
                " except ProcessLookupError: pass\n"
                " else: raise AssertionError('cancelled child survived')\n"
                "asyncio.run(main())\n"
            )
            result = subprocess.run(
                [sys.executable, str(probe), str(child)],
                capture_output=True,
                timeout=15,
                check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr.decode())


class BrowserCommandTest(unittest.IsolatedAsyncioTestCase):
    async def test_output_overflow_refuses_before_child_exit_and_reaps(self):
        for channel, size in (("stdout", 1_048_577), ("stderr", 65_537)):
            with self.subTest(channel=channel), tempfile.TemporaryDirectory() as directory:
                root = Path(directory).resolve()
                cli = root / "output.cjs"
                cli.write_text(
                    "const fs = require('node:fs');\n"
                    "fs.writeFileSync('child.pid', String(process.pid), {flag:'wx',mode:0o600});\n"
                    "const [channel, size] = process.argv.slice(3);\n"
                    "process[channel].write(Buffer.alloc(Number(size), 'x'));\n"
                    "setInterval(() => {}, 1000);\n"
                )
                backend = BackendRun(NativeRun(root, root, cli, {}), database_url="", setup_url="")
                browser = BrowserRun(backend, cli)
                try:
                    with self.assertRaisesRegex(LaunchError, "^BROWSER_COMMAND_FAILED$"):
                        await asyncio.wait_for(browser.command(channel, str(size)), timeout=2)
                finally:
                    pid = int((root / "child.pid").read_text())
                    with self.assertRaises(ProcessLookupError):
                        os.kill(pid, 0)
                    with self.assertRaises(ChildProcessError):
                        os.waitpid(pid, os.WNOHANG)

    async def test_exact_output_limits_preserve_bytes_and_nonzero_exit_refuses(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            cli = root / "output.cjs"
            cli.write_text(
                "if (process.argv[3] === 'fail') process.exit(7);\n"
                "process.stdout.write(Buffer.alloc(1048576, 'x'));\n"
                "process.stderr.write(Buffer.alloc(65536, 'e'));\n"
            )
            backend = BackendRun(NativeRun(root, root, cli, {}), database_url="", setup_url="")
            browser = BrowserRun(backend, cli)
            output = await asyncio.wait_for(browser.command("limits"), timeout=2)
            self.assertEqual(output, b"x" * 1_048_576)
            with self.assertRaisesRegex(LaunchError, "^BROWSER_COMMAND_FAILED$"):
                await asyncio.wait_for(browser.command("fail"), timeout=2)

    async def test_cancellation_kills_and_reaps_child_with_pending_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            cli = root / "output.cjs"
            cli.write_text(
                "require('node:fs').writeFileSync('child.pid', String(process.pid));\n"
                "process.stdout.write('partial');\n"
                "setInterval(() => {}, 1000);\n"
            )
            backend = BackendRun(NativeRun(root, root, cli, {}), database_url="", setup_url="")
            command = asyncio.create_task(BrowserRun(backend, cli).command("wait"))
            try:
                async with asyncio.timeout(2):
                    while not (root / "child.pid").exists():
                        await asyncio.sleep(0.01)
            finally:
                command.cancel()
                with self.assertRaises(asyncio.CancelledError):
                    await command
            pid = int((root / "child.pid").read_text())
            with self.assertRaises(ProcessLookupError):
                os.kill(pid, 0)
            with self.assertRaises(ChildProcessError):
                os.waitpid(pid, os.WNOHANG)


class ApprovalTest(unittest.TestCase):
    def test_exact_private_approval_and_refusals_without_dependencies(self):
        from tools.swarm.launch import LaunchError, operator_approval, retain
        from tools.swarm.import_assets import ImportFailure

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            candidate = {"candidate_sha256": "a" * 64, "cedar_policy_sha256": "b" * 64}
            with self.assertRaises(FileNotFoundError):
                operator_approval(root / "absent.json", candidate)
            cases = [
                b"{",
                json.dumps({**candidate, "operator_approved": False}).encode(),
                json.dumps(
                    {**candidate, "operator_approved": True, "candidate_sha256": "c" * 64}
                ).encode(),
                json.dumps(
                    {**candidate, "operator_approved": True, "cedar_policy_sha256": "c" * 64}
                ).encode(),
                json.dumps({**candidate, "operator_approved": True, "extra": 1}).encode(),
            ]
            for index, data in enumerate(cases):
                name = f"refusal-{index}.json"
                retain(root, name, data)
                with self.assertRaises((LaunchError, ImportFailure)):
                    operator_approval(root / name, candidate)
            retain(
                root, "approved.json", json.dumps({**candidate, "operator_approved": True}).encode()
            )
            self.assertEqual(operator_approval(root / "approved.json", candidate), "b" * 64)


class NativeLaunchTest(unittest.IsolatedAsyncioTestCase):
    async def test_retained_identity_binds_real_native_boot_without_policy_or_key_output(self):
        variant = os.environ.get("ENGRAM_SWARM_TEST_NATIVE_VARIANT", "g1")
        self.assertIn(variant, {"g1", "construction-v1"})
        with tempfile.TemporaryDirectory(prefix="sw-launch-", dir="/tmp") as directory:
            root = Path(directory).resolve()
            source = (
                ROOT
                / "demo/swarm/assets"
                / (
                    "construction-worksite-v1"
                    if variant == "construction-v1"
                    else "authored-worksite-v1"
                )
            )
            settings = root / "import.json"
            settings.write_text(
                json.dumps(
                    {
                        "workspace": str(root / "cache"),
                        "scene_root": str(source),
                        "allow_dependency_download": False,
                        "max_asset_bytes": 16_000_000,
                        "max_total_asset_bytes": 20_000_000,
                        "max_scene_extent_m": 100,
                    }
                )
            )
            imported = import_assets(source / "scene-package.json", settings)
            workspace = root / "run"
            workspace.mkdir(mode=0o700)
            identity = new_identity("swarm-launch-qualification", valid_for_seconds=86_400)
            if variant != "g1":
                identity["native_variant"] = variant
            binary = Path(os.environ["ENGRAM_SWARM_LAUNCH_BINARY"])
            async with NativeRun(workspace, Path(imported["asset_root"]), binary, identity) as run:
                candidate = run.candidate
                self.assertEqual(candidate["gateway_boot_id"], run.boot_id.hex())
                self.assertFalse(candidate["policy_activated"])
                self.assertEqual(candidate["model_calls"], 0)
                prepared = wire.GatewayInitialize.FromString(run.initialize)
                self.assertEqual(len(prepared.robots), 7)
                self.assertEqual(len(prepared.skills), 1)
                self.assertEqual(
                    candidate["configuration_sha256"], hashlib.sha256(run.initialize).hexdigest()
                )
                profile = wire.SimulationExecutionProfile.FromString(
                    base64.b64decode(candidate["execution_profile"])
                )
                self.assertEqual(profile.gateway_boot_id, run.boot_id)
                public = json.dumps(candidate).encode()
                for source_identity in [
                    identity["source"],
                    identity["driver"],
                    identity["verifier"],
                    *[r["sensor"] for r in identity["robots"]],
                ]:
                    seed = bytes(source_identity["seed"])
                    self.assertNotIn(seed, public)
                    self.assertNotIn(seed.hex().encode(), public)
                    self.assertNotIn(base64.b64encode(seed), public)
                self.assertTrue((workspace / "native/gateway.sock").exists())
                self.assertEqual(
                    json.loads((workspace / "identity.private.json").read_bytes()), identity
                )
                if os.environ.get("ENGRAM_SWARM_TEST_URL"):
                    async with BackendRun(
                        run,
                        database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                        setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                    ) as backend:
                        from engram_swarm.agents.mission_tools import MissionTools

                        tools = backend.mission_tools("supervisor")
                        self.assertIsInstance(tools, MissionTools)
                        from engram_swarm.agents.codex import ToolCall

                        context = await tools.tools()[0].handler(
                            ToolCall(
                                "test-thread",
                                "test-turn",
                                "read-context",
                                {
                                    "afterTaskName": "",
                                    "expectedMissionSequence": "0",
                                    "maxTasks": 16,
                                },
                            )
                        )
                        self.assertIn("context", context, context)
                        self.assertEqual(len(context["context"]["tasks"]), 1)
                        self.assertEqual(backend.ready["mission_id"], identity["mission_id"])
                        self.assertFalse(backend.ready["policy_activated"])
                        self.assertIsNone(backend.child.returncode)
                    self.assertIsNotNone(backend.child.returncode)
                    # Explicit synthetic approval input, confined to this newly
                    # owned test database. This is not an operative/LIVE approval.
                    async with BackendRun(
                        run,
                        database_url=os.environ["ENGRAM_SWARM_TEST_URL"],
                        setup_url=os.environ["ENGRAM_SWARM_TEST_ADMIN_URL"],
                        approved_policy_sha256=candidate["cedar_policy_sha256"],
                        ui_root=Path(os.environ["ENGRAM_SWARM_TEST_UI_ROOT"]),
                    ) as backend:
                        async with AsyncExitStack() as stack:
                            browser = None
                            if os.environ.get("ENGRAM_SWARM_BROWSER_CLI"):
                                browser = await stack.enter_async_context(
                                    BrowserRun(
                                        backend, Path(os.environ["ENGRAM_SWARM_BROWSER_CLI"])
                                    )
                                )

                            async def invoke(role, name, arguments, call_id):
                                tool = next(
                                    t for t in backend.mission_tools(role).tools() if t.name == name
                                )
                                result = await tool.handler(
                                    ToolCall("fixture-thread", "fixture-turn", call_id, arguments)
                                )
                                self.assertNotIn("error", result, result)
                                return result

                            query = {
                                "afterTaskName": "",
                                "expectedMissionSequence": "0",
                                "maxTasks": 16,
                            }
                            context = await invoke(
                                "supervisor", "get_mission_context", query, "before"
                            )
                            task = context["context"]["tasks"][0]
                            skill = task["skills"][0]
                            await invoke(
                                "supervisor",
                                "request_assignment",
                                {
                                    "taskName": task["taskName"],
                                    "taskRevision": task["taskRevision"],
                                    "robotRevision": skill["robotRevision"],
                                },
                                "assign",
                            )
                            context = await invoke(
                                "worker", "get_worker_context", query, "assigned"
                            )
                            task = context["context"]["tasks"][0]
                            await invoke(
                                "worker",
                                "request_skill",
                                {
                                    "taskName": task["taskName"],
                                    "taskRevision": task["taskRevision"],
                                    "robotRevision": task["skills"][0]["robotRevision"],
                                    "request": task["skills"][0]["request"],
                                },
                                "execute",
                            )
                            for attempt in range(40):
                                await asyncio.sleep(0.5)
                                if backend.child.returncode is not None:
                                    await backend.__aexit__(None, None, None)
                                    diagnostics = [
                                        p.read_text() for p in workspace.glob("backend-*.stderr")
                                    ]
                                    self.fail(f"backend stopped: {diagnostics}")
                                context = await invoke(
                                    "supervisor", "get_mission_context", query, f"poll-{attempt}"
                                )
                                if context["context"]["tasks"][0]["state"] == "TASK_STATE_VERIFIED":
                                    break
                            # Preserve typed native terminal facts even when canonical
                            # verification refuses; never archive launcher secrets.
                            import sqlite3
                            from google.protobuf.json_format import MessageToDict

                            report_root = Path(
                                os.environ.get(
                                    "ENGRAM_SWARM_EVIDENCE_DIR", str(ROOT / ".cache/swarm-evidence")
                                )
                            )
                            report_root.mkdir(parents=True, exist_ok=True)
                            with sqlite3.connect(
                                f"file:{workspace / 'native/gateway.sqlite3'}?mode=ro", uri=True
                            ) as journal:
                                reports = [
                                    MessageToDict(wire.AdapterReport.FromString(row[0]))
                                    for row in journal.execute(
                                        "SELECT bytes FROM reports WHERE bytes IS NOT NULL ORDER BY cursor"
                                    )
                                ]
                            (report_root / "native-terminal-reports.json").write_text(
                                json.dumps(reports, indent=2) + "\n"
                            )
                            (report_root / "canonical-context.json").write_text(
                                json.dumps(context, indent=2) + "\n"
                            )
                            self.assertEqual(
                                context["context"]["tasks"][0]["state"],
                                "TASK_STATE_VERIFIED",
                                context,
                            )
                            self.assertTrue(backend.ready["viewer_url"])

                            def browser_stream():
                                from urllib.request import Request, urlopen

                                browser_state = private_document(backend.browser_state_path)
                                cookie = (
                                    "engram_swarm_presentation="
                                    + browser_state["cookies"][0]["value"]
                                )
                                page = Request(
                                    backend.ready["viewer_url"],
                                    headers={
                                        "Cookie": cookie,
                                        "Sec-Fetch-Mode": "navigate",
                                        "Sec-Fetch-Dest": "document",
                                        "Sec-Fetch-Site": "none",
                                        "Sec-Fetch-User": "?1",
                                    },
                                )
                                with urlopen(page, timeout=5) as response:
                                    self.assertEqual(response.status, 200)
                                    self.assertIsNone(response.headers.get("Set-Cookie"))
                                    self.assertIn(b"<html", response.read(262145).lower())
                                request = Request(
                                    f"{backend.ready['origin']}/v0/swarm/missions/{identity['mission_id']}/stream",
                                    headers={"Cookie": cookie, "Sec-Fetch-Site": "same-origin"},
                                )
                                with urlopen(request, timeout=5) as response:
                                    for _ in range(8):
                                        line = response.readline(1048577)
                                        if line.startswith(b"data:"):
                                            return json.loads(line.removeprefix(b"data:"))
                                raise AssertionError("no presentation frame")

                            frame = await asyncio.to_thread(browser_stream)
                            self.assertEqual(frame["missionPhase"], "MISSION_PHASE_COMPLETE")
                            # Journal entries are bounded original canonical history,
                            # not synthesized task state or physics completion labels.
                            self.assertGreater(len(frame["events"]), 0)
                            self.assertLessEqual(len(frame["events"]), 32)
                            cursors = [int(event["cursor"]) for event in frame["events"]]
                            self.assertEqual(cursors, sorted(set(cursors)))
                            self.assertLessEqual(cursors[-1], int(frame["cursor"]))
                            kinds = {event["kind"] for event in frame["events"]}
                            self.assertTrue({"assignment", "decision", "outcome"}.issubset(kinds))
                            self.assertTrue(
                                any(
                                    event["kind"] == "outcome"
                                    and "Effect VERIFIED" in event["summary"]
                                    for event in frame["events"]
                                )
                            )
                            (report_root / "presentation-frame.json").write_text(
                                json.dumps(frame, indent=2) + "\n"
                            )
                            self.assertEqual(
                                len(frame["bodies"]), 49 if variant == "construction-v1" else 21
                            )
                            if variant == "construction-v1":
                                self.assertEqual(
                                    sum(b["bodyName"].startswith("part.") for b in frame["bodies"]),
                                    28,
                                )
                            complete = (workspace / "runtime-configuration.json").read_bytes()
                            self.assertEqual(
                                base64.b64decode(frame["configurationSha256"]),
                                hashlib.sha256(complete).digest(),
                            )
                            self.assertEqual(json.loads(complete)["mode"], "DETERMINISTIC")
                            if browser is not None:
                                output = ROOT / "output/playwright"
                                output.mkdir(parents=True, exist_ok=True)
                                snapshot = await browser.command("snapshot")
                                console = await browser.command("console", "error")
                                (output / "swarm-g1-console.txt").write_bytes(console)
                                (output / "swarm-g1-launch.txt").write_bytes(snapshot)
                                await browser.command(
                                    "screenshot", "--filename", str(output / "swarm-g1-launch.png")
                                )
                                self.assertNotIn(b"AWAITING SNAPSHOT", snapshot, console.decode())
                                self.assertIn(b"complete", snapshot, console.decode())
                                self.assertIn(b"Effect VERIFIED", snapshot)
                                self.assertNotIn(b"No journal events in this snapshot", snapshot)
                                await browser.command("video-stop")
                                browser.recording = False
                                shutil.copyfile(
                                    browser.recording_path,
                                    report_root / "canonical-journal.webm",
                                )

            self.assertFalse((workspace / "native/gateway.sock").exists())
            self.assertTrue((workspace / "candidate.json").is_file())


if __name__ == "__main__":
    unittest.main()
