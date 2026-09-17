"""Real Docker setup-failure acceptance; uses only this run's labeled resources."""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[3]


class MissionDatabaseCleanup(unittest.TestCase):
    def test_setup_failure_removes_owned_container_and_volume(self):
        self.assert_failed_setup_cleanup("meta", "meta.stderr", "division by zero")

    def test_failed_container_start_removes_partial_container_and_volume(self):
        self.assert_failed_setup_cleanup(
            "start", "start.stderr", "engram-cleanup-missing-entrypoint"
        )

    def test_partial_start_of_borrowed_fixture_is_cleaned(self):
        self.assert_failed_setup_cleanup(
            "start",
            "runner.stderr",
            "engram-cleanup-missing-entrypoint",
            [
                sys.executable,
                str(Path(__file__).resolve()),
                "MissionDatabaseCleanup.test_failed_borrowed_run_keeps_container_and_volume",
            ],
        )

    def assert_failed_setup_cleanup(self, fault, stderr_name, reason, command=None):
        docker = shutil.which("docker")
        self.assertIsNotNone(docker, "the real Docker daemon is required")
        evidence = Path(
            os.environ.get(
                "ENGRAM_CLEANUP_EVIDENCE_DIR",
                ROOT / ".cache/swarm-evidence/mission-cleanup" / str(uuid.uuid4()),
            )
        )
        evidence = evidence / self._testMethodName
        evidence.mkdir(parents=True, exist_ok=False)
        wrapper = evidence / "bin/docker"
        wrapper.parent.mkdir()
        wrapper.write_bytes(
            f"#!{Path(sys.executable).resolve()}\n".encode()
            + (Path(__file__).with_name("docker_fault.py")).read_bytes()
        )
        wrapper.chmod(0o700)
        environment = {
            **os.environ,
            "PATH": str(wrapper.parent) + os.pathsep + os.environ["PATH"],
            "ENGRAM_SWARM_EVIDENCE_DIR": str(evidence),
            "ENGRAM_CLEANUP_REAL_DOCKER": docker,
            "ENGRAM_CLEANUP_FAULT": fault,
            "ENGRAM_CLEANUP_EVIDENCE_DIR": str(evidence / "child"),
            "PYTHONDONTWRITEBYTECODE": "1",
        }
        try:
            result = subprocess.run(
                command or [sys.executable, str(ROOT / "tests/swarm/mission/run.py")],
                env=environment,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=20,
                check=False,
            )
            (evidence / "runner.stdout").write_bytes(result.stdout)
            (evidence / "runner.stderr").write_bytes(result.stderr)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(reason, (evidence / stderr_name).read_text())
            created = json.loads((evidence / "created-container.json").read_text())[0]
            container_ids = subprocess.check_output(
                [docker, "ps", "--all", "--quiet", "--no-trunc"], text=True
            ).splitlines()
            volumes = subprocess.check_output(
                [docker, "volume", "ls", "--quiet"], text=True
            ).splitlines()
            owned_volumes = [m["Name"] for m in created["Mounts"] if m["Type"] == "volume"]
            self.assertTrue(owned_volumes, "qualification must exercise the anonymous DB volume")
            observed = {
                "container_present": created["Id"] in container_ids,
                "remaining_owned_volumes": [name for name in owned_volumes if name in volumes],
            }
            (evidence / "cleanup-observed.json").write_text(json.dumps(observed, indent=2) + "\n")
            self.assertFalse(observed["container_present"], "setup leaked its owned container")
            self.assertEqual(observed["remaining_owned_volumes"], [])
        finally:
            # The expected red run leaks; remove only the identity this test created.
            intent = evidence / "creation-intent.json"
            if intent.is_file():
                record = json.loads(intent.read_text())
                inspection = subprocess.run(
                    [docker, "inspect", record["container"]], capture_output=True, check=False
                )
                if inspection.returncode == 0:
                    actual = json.loads(inspection.stdout)[0]
                    self.assertEqual(
                        actual["Config"]["Labels"].get("org.engram.swarm-mission"), record["owner"]
                    )
                    cleanup = subprocess.run(
                        [docker, "rm", "--force", "--volumes", actual["Id"]],
                        capture_output=True,
                        check=True,
                    )
                    (evidence / "test-owned-cleanup.stdout").write_bytes(cleanup.stdout)

    def test_failed_borrowed_run_keeps_container_and_volume(self):
        docker = shutil.which("docker")
        self.assertIsNotNone(docker, "the real Docker daemon is required")
        evidence = (
            Path(
                os.environ.get(
                    "ENGRAM_CLEANUP_EVIDENCE_DIR",
                    ROOT / ".cache/swarm-evidence/mission-cleanup" / str(uuid.uuid4()),
                )
            )
            / self._testMethodName
        )
        evidence.mkdir(parents=True, exist_ok=False)
        owner = str(uuid.uuid4())
        name = "engram-swarm-mission-" + owner
        image_name = os.environ.get("ENGRAM_DATABASE_TEST_IMAGE", "engram-db:m0-007-test")
        image_id = subprocess.check_output(
            [docker, "image", "inspect", image_name, "--format", "{{.Id}}"], text=True
        ).strip()
        container = name
        try:
            container = subprocess.check_output(
                [
                    docker,
                    "run",
                    "--pull=never",
                    "--detach",
                    "--name",
                    name,
                    "--label",
                    "org.engram.swarm-mission=" + owner,
                    "--network",
                    "none",
                    "--env",
                    "POSTGRES_PASSWORD=synthetic-cleanup-only",
                    image_id,
                ],
                text=True,
            ).strip()
            before = json.loads(subprocess.check_output([docker, "inspect", container]))[0]
            (evidence / "created-container.json").write_text(json.dumps(before, indent=2) + "\n")
            receipt = evidence / "borrowed-receipt.json"
            receipt.write_text(json.dumps({"owner": owner, "container": name, "port": 1}) + "\n")
            # Fail a real post-ownership filesystem write before any Rust test runs.
            (evidence / "environment.json").mkdir()
            result = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "tests/swarm/mission/run.py"),
                    "--database-receipt",
                    str(receipt),
                ],
                env={**os.environ, "ENGRAM_SWARM_EVIDENCE_DIR": str(evidence)},
                stdin=subprocess.DEVNULL,
                capture_output=True,
                timeout=20,
                check=False,
            )
            (evidence / "runner.stdout").write_bytes(result.stdout)
            (evidence / "runner.stderr").write_bytes(result.stderr)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"IsADirectoryError", result.stderr)
            after = json.loads(subprocess.check_output([docker, "inspect", container]))[0]
            self.assertEqual(before["Id"], after["Id"])
            self.assertEqual(before["Mounts"], after["Mounts"])
            volumes = [m["Name"] for m in before["Mounts"] if m["Type"] == "volume"]
            self.assertTrue(volumes)
            subprocess.run([docker, "volume", "inspect", *volumes], capture_output=True, check=True)
            (evidence / "borrowed-preserved.json").write_text(
                json.dumps({"container_id": container, "owned_volumes_preserved": volumes}) + "\n"
            )
        finally:
            actual = json.loads(subprocess.check_output([docker, "inspect", container]))[0]
            self.assertEqual(actual["Config"]["Labels"]["org.engram.swarm-mission"], owner)
            cleanup = subprocess.run(
                [docker, "rm", "--force", "--volumes", actual["Id"]],
                capture_output=True,
                check=True,
            )
            (evidence / "test-owned-cleanup.stdout").write_bytes(cleanup.stdout)


if __name__ == "__main__":
    unittest.main()
