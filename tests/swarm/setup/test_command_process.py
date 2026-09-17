"""Actual setup subprocess/descendant lifecycle through the public command seam."""

import asyncio
import contextlib
import json
import os
from pathlib import Path
import signal
import sys
import tempfile
import unittest

from tools.swarm.launch import LaunchError
from tools.swarm.local_setup import command


DESCENDANT = """
import json,os,signal,sys,time
from pathlib import Path
signal.signal(signal.SIGTERM,signal.SIG_IGN)
Path(sys.argv[1],'descendant.json').write_text(json.dumps({'pid':os.getpid(),'group':os.getpgrp()}))
print('descendant holds stdout open',flush=True)
time.sleep(120)
"""

LEADER = """
import json,os,signal,subprocess,sys,time
from pathlib import Path
root=Path(sys.argv[1])
root.joinpath('leader.json').write_text(json.dumps({'pid':os.getpid(),'group':os.getpgrp()}))
subprocess.Popen([sys.executable,'-c',sys.argv[3],str(root)])
while not root.joinpath('descendant.json').exists(): time.sleep(0.005)
if sys.argv[2]=='exit': sys.exit(0)
if sys.argv[2]=='overflow': os.write(1,b'x'*4194305)
signal.signal(signal.SIGTERM,signal.SIG_IGN)
time.sleep(120)
"""


class SetupCommandProcessTest(unittest.IsolatedAsyncioTestCase):
    async def exercise(self, mode, *, cancel=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            pending = asyncio.create_task(
                command(
                    root,
                    "process-probe",
                    [sys.executable, "-c", LEADER, str(root), mode, DESCENDANT],
                    timeout=60 if cancel else 0.5 if mode != "overflow" else 5,
                )
            )
            try:
                if cancel:
                    async with asyncio.timeout(2):
                        while not root.joinpath("descendant.json").exists():
                            await asyncio.sleep(0.01)
                    pending.cancel()
                done, _ = await asyncio.wait([pending], timeout=3)
                self.assertIn(pending, done, "command cleanup blocked on descendant-held pipes")
                if cancel:
                    with self.assertRaises(asyncio.CancelledError):
                        await pending
                else:
                    expected = (
                        "SETUP_OUTPUT_LIMIT" if mode == "overflow" else "SETUP_PROCESS_UNAVAILABLE"
                    )
                    with self.assertRaisesRegex(LaunchError, "^" + expected + "$"):
                        await pending
                leader = json.loads(root.joinpath("leader.json").read_text())
                descendant = json.loads(root.joinpath("descendant.json").read_text())
                self.assertEqual(leader["group"], leader["pid"])
                self.assertEqual(descendant["group"], leader["pid"])
                self.assertNotEqual(leader["group"], os.getpgrp())
                async with asyncio.timeout(1):
                    for identity in (leader, descendant):
                        while True:
                            try:
                                os.kill(identity["pid"], 0)
                            except ProcessLookupError:
                                break
                            await asyncio.sleep(0.01)
                with self.assertRaises(ChildProcessError):
                    os.waitpid(leader["pid"], os.WNOHANG)
            finally:
                # Clean only the concrete test descendants even when the old
                # implementation leaks them; never signal the shared test group.
                for name in ("descendant.json", "leader.json"):
                    if root.joinpath(name).exists():
                        identity = json.loads(root.joinpath(name).read_text())
                        with contextlib.suppress(ProcessLookupError):
                            if os.getpgid(identity["pid"]) == identity["group"]:
                                os.kill(identity["pid"], signal.SIGKILL)
                pending.cancel()
                with contextlib.suppress(asyncio.CancelledError, LaunchError):
                    await asyncio.wait_for(pending, 2)

    async def test_timeout_stops_descendant_after_live_or_exited_leader(self):
        for mode in ("stay", "exit"):
            with self.subTest(mode=mode):
                await self.exercise(mode)

    async def test_cancellation_stops_group_and_reaps_leader(self):
        await self.exercise("stay", cancel=True)

    async def test_output_limit_stops_descendant(self):
        await self.exercise("overflow")

    async def test_normal_output_and_nonzero_receipts_are_preserved(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            body = "import os,sys; data=sys.stdin.buffer.read(); os.write(1,b'out:'+data); os.write(2,b'err'); sys.exit(int(sys.argv[1]))"
            for status in (0, 7):
                pending = command(
                    root,
                    f"normal-{status}",
                    [sys.executable, "-c", body, str(status)],
                    data=b"input",
                )
                if status:
                    with self.assertRaisesRegex(LaunchError, "^SETUP_NORMAL_7_FAILED$"):
                        await pending
                else:
                    self.assertEqual(await pending, b"out:input")
                output = list(root.glob(f"normal-{status}-*.stdout"))
                error = list(root.glob(f"normal-{status}-*.stderr"))
                self.assertEqual(len(output), 1)
                self.assertEqual(len(error), 1)
                self.assertEqual(output[0].read_bytes(), b"out:input")
                self.assertEqual(error[0].read_bytes(), b"err")


if __name__ == "__main__":
    unittest.main()


class WrapperInputTest(unittest.TestCase):
    def test_fifo_wrapper_refuses_without_waiting_for_writer(self):
        import subprocess

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            (root / "database-settings.private.json").write_text("{}")
            (root / "database-owner.json").write_text("{}")
            os.mkfifo(root / "psql-wrapper", 0o700)
            result = subprocess.run(
                [
                    sys.executable,
                    "-c",
                    "import asyncio,sys; from pathlib import Path; "
                    "from tools.swarm.local_setup import migrate; "
                    "asyncio.run(migrate(Path(sys.argv[1]), {}, 'health'))",
                    str(root),
                ],
                capture_output=True,
                timeout=2,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"PSQL_WRAPPER_CONFLICT", result.stderr)
