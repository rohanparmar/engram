"""Exercise the actual private native process through the qualification bridge."""

from __future__ import annotations

import json
from pathlib import Path
import selectors
import subprocess
import sys
import tempfile
import unittest
from uuid import UUID

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram_swarm.sim.transport import uuid7  # noqa: E402


class NativeBridge(unittest.TestCase):
    def test_native_bootstrap_reports_actual_boot_and_shuts_down_its_process(self):
        parent = ROOT / ".cache/gw"
        parent.mkdir(parents=True, exist_ok=True)
        directory = Path(tempfile.mkdtemp(prefix="g1-", dir=parent))
        child = subprocess.Popen(
            [
                sys.executable,
                "-B",
                str(Path(__file__).with_name("gateway_bridge.py")),
                str(directory),
            ],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        try:
            child.stdin.write(
                (json.dumps({"operator": str(uuid7()), "driver": str(uuid7())}) + "\n").encode()
            )
            child.stdin.flush()
            with selectors.DefaultSelector() as ready:
                ready.register(child.stdout, selectors.EVENT_READ)
                self.assertTrue(ready.select(timeout=15), "native bridge startup timed out")
            raw = child.stdout.readline(65537)
            self.assertTrue(raw, "native bridge exited before authenticated Hello")
            hello = json.loads(raw)
            self.assertEqual(set(hello), {"boot_id", "monotonic_ns", "metadata"})
            self.assertEqual(UUID(hex=hello["boot_id"]).version, 7)
            self.assertGreater(hello["monotonic_ns"], 0)
            self.assertEqual(hello["metadata"]["target_xy_m"], [1.0, -2.0])
            child.stdin.write(b'{"operation":"stop"}\n')
            child.stdin.flush()
            stdout, stderr = child.communicate(timeout=15)
            self.assertEqual(child.returncode, 0, stderr.decode())
            self.assertEqual(stdout, b"")
            self.assertEqual(stderr, b"")
            receipt = json.loads((directory / "gateway-process.json").read_text())
            self.assertEqual(receipt["exit_code"], 0)
            self.assertFalse((directory / "gateway.sock").exists())
        finally:
            if child.poll() is None:
                child.terminate()
            stdout, stderr = child.communicate(timeout=15)
            (directory / "bridge.stdout").write_bytes(stdout)
            (directory / "bridge.stderr").write_bytes(stderr)


if __name__ == "__main__":
    unittest.main()
