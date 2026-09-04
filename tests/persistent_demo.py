"""Public operator-interface tests for the E-01 persistent local profile."""

import hashlib
import json
import os
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from urllib.request import ProxyHandler, Request, build_opener

REPO = Path(__file__).resolve().parents[1]
SCRIPT = REPO / "scripts" / "persistent_demo.py"


class PersistentProfileTests(unittest.TestCase):
    def test_source_policy_configuration_is_explicit_and_pinned(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            state = Path(parent) / "profile"
            command = [sys.executable, str(SCRIPT), "--state-dir", str(state)]
            subprocess.run([*command, "init"], capture_output=True, check=True)
            path = state / "profile.json"
            config = json.loads(path.read_bytes())
            for policy in (
                {"path": "relative.json", "sha256": "0" * 64},
                {"path": "/policy.json", "sha256": "A" * 64},
                {"path": "/policy.json"},
                {"path": "/policy.json", "sha256": "0" * 64, "trust_all": True},
            ):
                config["source_policy"] = policy
                path.write_text(json.dumps(config))
                result = subprocess.run([*command, "status"], capture_output=True, text=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(json.loads(result.stderr)["reason"], "INVALID_SOURCE_POLICY_PIN")
            config["source_policy"] = {"path": str(state / "source.json"), "sha256": "0" * 64}
            path.write_text(json.dumps(config))
            result = subprocess.run([*command, "status"], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_private_custom_profile_and_archive_are_ignored_by_git(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            subprocess.run(["git", "init", "--quiet", parent], check=True)
            state = Path(parent) / "custom-profile"
            subprocess.run(
                [sys.executable, str(SCRIPT), "--state-dir", str(state), "init"],
                capture_output=True,
                check=True,
            )
            for directory in (state, state.with_name("custom-profile.retired-test")):
                if directory != state:
                    state.rename(directory)
                ignored = subprocess.run(
                    ["git", "-C", parent, "check-ignore", str(directory / "profile.json")],
                    capture_output=True,
                )
                self.assertEqual(ignored.returncode, 0)

    def test_stale_running_receipt_requires_supervisor_reconciliation(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            state = Path(parent) / "profile"
            command = [sys.executable, str(SCRIPT), "--state-dir", str(state)]
            subprocess.run([*command, "init"], capture_output=True, check=True)
            (state / "runtime.json").write_text(json.dumps({"status": "RUNNING"}))
            result = subprocess.run([*command, "status"], capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(
                json.loads(result.stderr)["reason"], "SUPERVISOR_LOST_RECONCILIATION_REQUIRED"
            )

    def test_reset_requires_exact_identity_and_symlink_state_is_rejected(self):
        with tempfile.TemporaryDirectory(prefix="engram-profile-test-") as parent:
            state = Path(parent) / "profile"
            command = [sys.executable, str(SCRIPT), "--state-dir", str(state)]
            subprocess.run([*command, "init"], capture_output=True, check=True)
            original = (state / "profile.json").read_bytes()
            result = subprocess.run(
                [*command, "--confirm-profile-id", "wrong", "reset"], capture_output=True, text=True
            )
            self.assertEqual(json.loads(result.stderr)["reason"], "RESET_REQUIRES_EXACT_PROFILE_ID")
            self.assertEqual((state / "profile.json").read_bytes(), original)
            link = Path(parent) / "symlink-profile"
            link.symlink_to(state, target_is_directory=True)
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--state-dir", str(link), "status"],
                capture_output=True,
                text=True,
            )
            self.assertEqual(json.loads(result.stderr)["reason"], "PROFILE_NOT_INITIALIZED")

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
        docker = runpy.run_path(str(SCRIPT))["docker_command"]()
        with tempfile.TemporaryDirectory(prefix="engram-profile-live-") as parent:
            state = Path(parent) / "profile"
            command = [
                "/usr/bin/env",
                f"DOCKER_HOST={docker[-1]}",
                sys.executable,
                str(SCRIPT),
                "--state-dir",
                str(state),
            ]
            subprocess.run([*command, "init"], capture_output=True, check=True)
            profile_path = state / "profile.json"
            profile = json.loads(profile_path.read_bytes())
            source_policy = state / "source-policy.json"
            source_policy.write_bytes(
                (REPO / "config/event-source-admission/draft-m3-009-adapter-source-profile.json")
                .read_bytes()
                .replace(b'"policy_epoch": 1', b'"policy_epoch": 2')
            )
            profile["source_policy"] = {
                "path": str(source_policy),
                "sha256": hashlib.sha256(source_policy.read_bytes()).hexdigest(),
            }
            profile_path.write_text(json.dumps(profile))
            original = (state / "profile.json").read_bytes()
            config = json.loads(original)
            container = "engram-memory-" + config["profile_id"]
            collision_created = False

            def read_entity():
                request = Request(
                    f"http://127.0.0.1:{config['ports']['api']}/v1/entities/01920000-1234-7000-8000-000000000619",
                    headers={"X-Engram-Memory-Capability": config["read_capability"]},
                )
                with build_opener(ProxyHandler({})).open(request, timeout=3) as response:
                    return json.load(response)

            try:
                collision_volume = container + "-data"
                subprocess.run(
                    [
                        *docker,
                        "volume",
                        "create",
                        "--label",
                        "io.engram.persistent-profile=test-other-owner",
                        collision_volume,
                    ],
                    capture_output=True,
                    check=True,
                )
                collision_created = True
                collision = subprocess.run([*command, "up"], capture_output=True, text=True)
                self.assertNotEqual(collision.returncode, 0)
                self.assertEqual(
                    json.loads(collision.stderr)["reason"], "RESOURCE_OWNERSHIP_MISMATCH"
                )
                inspection = subprocess.run(
                    [*docker, "volume", "inspect", collision_volume],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertEqual(
                    json.loads(inspection.stdout)[0]["Labels"]["io.engram.persistent-profile"],
                    "test-other-owner",
                )
                subprocess.run(
                    [*docker, "volume", "rm", collision_volume], capture_output=True, check=True
                )
                collision_created = False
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
                self.assertEqual(
                    first_receipt["source_policy_sha256"], profile["source_policy"]["sha256"]
                )
                stored_policy = subprocess.run(
                    [
                        *docker,
                        "exec",
                        container,
                        "psql",
                        "--no-psqlrc",
                        "--username",
                        "postgres",
                        "--dbname",
                        "engram",
                        "--tuples-only",
                        "--no-align",
                        "--command",
                        "SELECT encode(policy_snapshot_sha256, 'hex') FROM engram.site_event_local_policy",
                    ],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                self.assertEqual(stored_policy.stdout.strip(), profile["source_policy"]["sha256"])
                subprocess.run(
                    [
                        *docker,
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
                policy_bytes = source_policy.read_bytes()
                source_policy.write_bytes(b"{}")
                running = subprocess.run(
                    [*command, "status"], capture_output=True, text=True, check=True
                )
                self.assertEqual(json.loads(running.stdout)["status"], "RUNNING")
                self.assertEqual(read_entity(), entity_before)
                source_policy.write_bytes(policy_bytes)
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
                subprocess.run([*docker, "stop", container], capture_output=True, check=True)
                unavailable = subprocess.run([*command, "status"], capture_output=True, text=True)
                self.assertNotEqual(unavailable.returncode, 0)
                self.assertEqual(json.loads(unavailable.stderr)["reason"], "DATABASE_NOT_RUNNING")
                reset = subprocess.run(
                    [*command, "--confirm-profile-id", config["profile_id"], "reset"],
                    capture_output=True,
                    text=True,
                    check=True,
                )
                reset_receipt = json.loads(reset.stdout)
                self.assertNotEqual(reset_receipt["profile_id"], config["profile_id"])
                archive = Path(reset_receipt["retained_archive"])
                self.assertEqual((archive / "profile.json").read_bytes(), original)
                self.assertEqual(
                    (archive / "evidence/retained.txt").read_text(), "owned evidence survives"
                )
            finally:
                subprocess.run([*command, "down"], capture_output=True)
                config = json.loads(original)
                name = "engram-memory-" + config["profile_id"]
                for kind, resource in (("container", name), ("volume", name + "-data")):
                    inspection = subprocess.run(
                        [*docker, kind, "inspect", resource], capture_output=True, text=True
                    )
                    if inspection.returncode == 0:
                        item = json.loads(inspection.stdout)[0]
                        labels = item["Config"]["Labels"] if kind == "container" else item["Labels"]
                        expected_owner = (
                            "test-other-owner"
                            if kind == "volume" and collision_created
                            else config["profile_id"]
                        )
                        self.assertEqual(labels["io.engram.persistent-profile"], expected_owner)
                        subprocess.run(
                            [*docker, kind, "rm", resource], capture_output=True, check=True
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
