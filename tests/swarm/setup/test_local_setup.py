"""Actual installed setup, migration, login and persistent stop/start boundary."""

import asyncio
import hashlib
import json
import sys
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from tools.swarm.local_setup import command, execute
from tools.swarm.launch import LaunchError

ROOT = Path(__file__).resolve().parents[3]


def source_snapshot():
    paths = [
        "tools/swarm/local_setup.py",
        "tools/swarm/launch.py",
        "tests/swarm/setup/test_local_setup.py",
        "services/inspector-api/src/bin/engram-swarm.rs",
        "services/hub/src/mission/local_database.rs",
        ".cache/swarm-cargo-target/debug/engram-swarm",
    ]
    return {
        path: hashlib.sha256((ROOT / path).read_bytes()).hexdigest()
        for path in paths
        if (ROOT / path).exists()
    }


class PersistentSetupTest(unittest.IsolatedAsyncioTestCase):
    async def test_setup_retry_and_stop_preserve_owned_database(self):
        before = source_snapshot()
        evidence = Path(os.environ["ENGRAM_SWARM_SETUP_EVIDENCE"])
        evidence.mkdir(parents=True, exist_ok=True)
        (evidence / "sources-before.json").write_text(json.dumps(before, indent=2) + "\n")
        for path, digest in before.items():
            if not path.startswith(".cache/"):
                (evidence / (digest + ".source")).write_bytes((ROOT / path).read_bytes())
        with tempfile.TemporaryDirectory(prefix="sw-setup-", dir="/tmp") as temporary:
            directory = Path(temporary).resolve()
            config = directory / "config.json"
            config.write_text(
                json.dumps(
                    {
                        "schema_version": "engram.swarm-demo/local-setup.v1",
                        "workspace": str(directory / "workspace"),
                        "mode": "DETERMINISTIC",
                        "allow_dependency_download": False,
                        "database_image": os.environ["ENGRAM_SWARM_SETUP_IMAGE"],
                        "binary": str(ROOT / ".cache/swarm-cargo-target/debug/engram-swarm"),
                        "scene_package": str(
                            ROOT / "demo/swarm/assets/authored-worksite-v1/scene-package.json"
                        ),
                        "ui_root": os.environ["ENGRAM_SWARM_TEST_UI_ROOT"],
                        "browser_cli": os.environ["ENGRAM_SWARM_BROWSER_CLI"],
                    }
                )
            )
            config.chmod(0o600)
            owner = None
            try:
                ready = await execute("setup", config)
                self.assertEqual(ready["status"], "SETUP_READY")
                self.assertEqual(ready["model_calls"], 0)
                self.assertFalse(ready["policy_activated"])
                self.assertNotIn("postgresql", json.dumps(ready))
                owner = json.loads((directory / "workspace/database-owner.json").read_text())
                self.assertEqual(await execute("setup", config), ready)
                limits = await command(
                    directory / "workspace",
                    "query-timeouts",
                    [
                        str(directory / "workspace/psql-wrapper"),
                        "--host",
                        "127.0.0.1",
                        "--username",
                        "postgres",
                        "--dbname",
                        "engram",
                        "--tuples-only",
                        "--no-align",
                        "--command",
                        "SELECT current_setting('statement_timeout'), "
                        "current_setting('lock_timeout'), "
                        "current_setting('idle_in_transaction_session_timeout')",
                    ],
                )
                self.assertEqual(limits.strip(), b"45s|5s|45s")
                child = await asyncio.create_subprocess_exec(
                    sys.executable,
                    "-m",
                    "tools.swarm.local_setup",
                    "up",
                    "--config",
                    str(config),
                    cwd=ROOT,
                    env={
                        **os.environ,
                        "PYTHONPATH": f"{ROOT}:{ROOT / 'python'}:{ROOT / 'gen/python'}",
                    },
                    stdout=asyncio.subprocess.PIPE,
                    stderr=asyncio.subprocess.PIPE,
                )
                try:
                    for _ in range(5):
                        line = await asyncio.wait_for(child.stdout.readline(), 30)
                        if not line:
                            self.fail((await child.stderr.read()).decode())
                        if "viewer_url" in json.loads(line):
                            break
                    else:
                        self.fail("owned foreground launch did not become ready")
                    browser_ready = directory / "workspace/run/browser-ready.json"
                    for _ in range(100):
                        if browser_ready.exists():
                            break
                        if child.returncode is not None:
                            self.fail((await child.stderr.read()).decode())
                        await asyncio.sleep(0.1)
                    self.assertTrue(browser_ready.exists(), "real browser did not start recording")
                    await asyncio.sleep(1)
                    self.assertEqual((await execute("status", config))["launcher"], "running")
                    self.assertEqual((await execute("down", config))["status"], "STOPPED_PRESERVED")
                    await asyncio.wait_for(child.wait(), 15)
                    video = Path(json.loads(browser_ready.read_text())["recording_path"])
                    self.assertGreater(video.stat().st_size, 1000)
                    (evidence / "persistent-inspection.webm").write_bytes(video.read_bytes())
                finally:
                    if child.returncode is None:
                        child.terminate()
                        await asyncio.wait_for(child.wait(), 15)
                self.assertEqual((await execute("down", config))["status"], "STOPPED_PRESERVED")
                self.assertEqual((await execute("status", config))["database"], "exited")
                again = await execute("setup", config)
                self.assertEqual(again, ready)
                self.assertEqual(
                    json.loads((directory / "workspace/database-owner.json").read_text()), owner
                )
                self.assertEqual((await execute("status", config))["database"], "running")
                original = config.read_bytes()
                changed = json.loads(original)
                changed["database_image"] = "sha256:" + "1" * 64
                config.write_text(json.dumps(changed))
                with self.assertRaisesRegex(LaunchError, "RETAINED_INPUT_CONFLICT"):
                    await execute("setup", config)
                config.write_bytes(original)
            finally:
                workspace = directory / "workspace"
                settings_path = workspace / "database-settings.private.json"
                private_values = []
                if settings_path.exists():
                    settings = json.loads(settings_path.read_text())
                    private_values = [
                        settings[key].encode()
                        for key in ("admin_password", "app_password", "consent_password")
                    ]
                for pattern in ("*.stdout", "*.stderr"):
                    for log in workspace.glob(pattern):
                        raw = log.read_bytes()
                        self.assertFalse(
                            any(value in raw for value in private_values),
                            "private credential in child output",
                        )
                        (evidence / log.name).write_bytes(raw)
                after = source_snapshot()
                (evidence / "sources-after.json").write_text(json.dumps(after, indent=2) + "\n")
                receipt = directory / "workspace/database-owner.json"
                if receipt.exists():
                    owner = json.loads(receipt.read_text())
                    inspected = subprocess.run(
                        [
                            "docker",
                            "inspect",
                            "--format",
                            '{{index .Config.Labels "org.engram.swarm-runtime"}}',
                            owner["container_id"],
                        ],
                        capture_output=True,
                        check=True,
                    )
                    self.assertEqual(inspected.stdout.decode().strip(), owner["owner"])
                    subprocess.run(
                        ["docker", "rm", "--force", owner["container_id"]],
                        capture_output=True,
                        check=True,
                    )
                    subprocess.run(
                        ["docker", "volume", "rm", owner["volume"]], capture_output=True, check=True
                    )
                elif settings_path.exists():
                    volume = settings["volume"]
                    listing = subprocess.run(
                        [
                            "docker",
                            "volume",
                            "ls",
                            "--quiet",
                            "--filter",
                            "label=org.engram.swarm-runtime=" + settings["owner"],
                        ],
                        capture_output=True,
                        check=True,
                    )
                    if volume in listing.stdout.decode().splitlines():
                        subprocess.run(
                            ["docker", "volume", "rm", volume], capture_output=True, check=True
                        )
                self.assertEqual(before, after, "setup implementation changed during run")
