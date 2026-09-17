"""Test-only credential handoff reaches the actual native process boundary."""

import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest
from engram_swarm.sim.gateway_wire import uuid7

ROOT = Path(__file__).resolve().parents[3]


class ManipulationBridgeTests(unittest.TestCase):
    def test_requested_private_client_material_is_available_before_bridge_returns(self):
        setup = {
            "operator": str(uuid7()),
            "driver": str(uuid7()),
            "export_client_credentials": True,
        }
        with tempfile.TemporaryDirectory(prefix="manip-bridge-", dir="/tmp") as directory:
            completed = subprocess.run(
                [
                    sys.executable,
                    "-B",
                    str(ROOT / "tests/swarm/manipulation/gateway_capture.py"),
                    directory,
                ],
                input=json.dumps(setup) + "\n" + json.dumps({"operation": "stop"}) + "\n",
                text=True,
                capture_output=True,
                timeout=30,
                check=False,
            )
            self.assertEqual(
                completed.returncode,
                0,
                completed.stderr
                + (Path(directory) / "gateway.stderr").read_text()
                + (Path(directory) / "gateway.stdout").read_text(),
            )
            json.loads(completed.stdout)
            path = Path(directory) / "native-client.private.json"
            self.assertTrue(
                path.is_file(), "bridge omitted explicitly requested Rust client credentials"
            )
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            material = json.loads(path.read_text())
            self.assertEqual(material["peer_uid"], os.geteuid())
            self.assertEqual(set(material["keys"]), {"operator", "driver"})
            for secret in material["keys"].values():
                self.assertEqual(len(bytes.fromhex(secret)), 32)
                self.assertNotIn(secret, completed.stdout + completed.stderr)
