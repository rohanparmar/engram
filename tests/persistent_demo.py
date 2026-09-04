"""Public operator-interface tests for the E-01 persistent local profile."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from urllib.request import ProxyHandler, Request, build_opener

REPO = Path(__file__).resolve().parents[1]
SCRIPT = REPO / "scripts" / "persistent_demo.py"


class PersistentProfileTests(unittest.TestCase):
    def test_live_mode_does_not_fall_back_or_create_state(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            state = Path(parent) / "live"
            result = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    "--state-dir",
                    str(state),
                    "--mode",
                    "captured-live-model-sim",
                    "init",
                ],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(json.loads(result.stderr)["status"], "BLOCKED")
            self.assertFalse(state.exists())

    @unittest.skipUnless(
        os.environ.get("ENGRAM_PERSISTENT_DEMO_INTEGRATION") == "1", "requires local Docker"
    )
    def test_real_services_restart_without_replacing_owned_state(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-live-") as parent:
            state = Path(parent) / "profile"
            command = [sys.executable, str(SCRIPT), "--state-dir", str(state)]
            subprocess.run([*command, "init"], capture_output=True, check=True)
            original = (state / "profile.json").read_bytes()
            config = json.loads(original)
            container = "engram-memory-" + config["profile_id"]

            def read_entity():
                request = Request(
                    f"http://127.0.0.1:{config['ports']['api']}/v1/entities/01920000-1234-7000-8000-000000000619",
                    headers={"X-Engram-Memory-Capability": config["read_capability"]},
                )
                with build_opener(ProxyHandler({})).open(request, timeout=3) as response:
                    return json.load(response)

            try:
                first = subprocess.run([*command, "up"], capture_output=True, text=True)
                self.assertEqual(
                    first.returncode,
                    0,
                    first.stderr + (state / "operations.log").read_text()
                    if (state / "operations.log").exists()
                    else first.stderr,
                )
                first_receipt = json.loads(first.stdout)
                self.assertEqual(first_receipt["status"], "RUNNING")
                self.assertEqual(first_receipt["source_events_seeded"], 0)
                subprocess.run(
                    [
                        "docker",
                        "exec",
                        "--workdir",
                        "/workspace",
                        container,
                        "bash",
                        "services/hub/bin/entity-claims",
                        "postgresql://postgres@127.0.0.1:5432/engram",
                        config["tenant_id"],
                        config["site_id"],
                        config["actor_id"],
                        "household",
                        "entity-create",
                        "01920000-1234-7000-8000-000000000619",
                        "OBJECT",
                        "ACTIVE",
                        "Persistence test object",
                        "PERSONAL",
                    ],
                    check=True,
                    capture_output=True,
                )
                entity_before = read_entity()
                marker = state / "evidence" / "retained.txt"
                marker.write_text("owned evidence survives", encoding="utf-8")
                subprocess.run([*command, "down"], capture_output=True, check=True)
                second = subprocess.run([*command, "up"], capture_output=True, text=True)
                self.assertEqual(second.returncode, 0, second.stderr)
                second_receipt = json.loads(second.stdout)
                self.assertNotEqual(first_receipt["run_id"], second_receipt["run_id"])
                self.assertEqual(
                    first_receipt["database_volume"], second_receipt["database_volume"]
                )
                self.assertEqual((state / "profile.json").read_bytes(), original)
                self.assertEqual(marker.read_text(), "owned evidence survives")
                self.assertEqual(read_entity(), entity_before)
            finally:
                subprocess.run([*command, "down"], capture_output=True)
                config = json.loads(original)
                name = "engram-memory-" + config["profile_id"]
                for kind, resource in (("container", name), ("volume", name + "-data")):
                    inspection = subprocess.run(
                        ["docker", kind, "inspect", resource], capture_output=True, text=True
                    )
                    if inspection.returncode == 0:
                        item = json.loads(inspection.stdout)[0]
                        labels = item["Config"]["Labels"] if kind == "container" else item["Labels"]
                        self.assertEqual(
                            labels["io.engram.persistent-profile"], config["profile_id"]
                        )
                        subprocess.run(
                            ["docker", kind, "rm", resource], capture_output=True, check=True
                        )

    def test_init_is_explicit_and_preserves_identity_on_repeated_invocation(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            state = Path(parent) / "profile"
            command = [sys.executable, str(SCRIPT), "--state-dir", str(state), "init"]
            first = subprocess.run(command, capture_output=True, text=True, check=True)
            receipt = json.loads(first.stdout)
            self.assertEqual(receipt["status"], "INITIALIZED")
            self.assertEqual(receipt["mode"], "fixture-ci")
            config = (state / "profile.json").read_bytes()
            second = subprocess.run(command, capture_output=True, text=True)
            self.assertNotEqual(second.returncode, 0)
            self.assertEqual((state / "profile.json").read_bytes(), config)
            self.assertEqual(state.stat().st_mode & 0o777, 0o700)
            self.assertEqual((state / "profile.json").stat().st_mode & 0o777, 0o600)
            self.assertNotIn("password", first.stdout)
            self.assertNotIn("capability", first.stdout)


if __name__ == "__main__":
    unittest.main()
