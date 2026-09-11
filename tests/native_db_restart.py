"""No Docker runtime: adversarial owned-resource restart helper checks."""

import copy
import importlib.util
from pathlib import Path
import unittest
import subprocess
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "owned_restart", ROOT / "tests/site-ledger/owned_restart.py"
)
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)


class OwnershipTests(unittest.TestCase):
    def setUp(self):
        self.descriptor = {
            "container": "a" * 64,
            "owner": "engram-native-db-" + "1" * 32,
            "volume": "test-volume",
            "endpoint": "unix:///tmp/test-docker.sock",
        }
        self.container = {
            "Id": "a" * 64,
            "Config": {"Labels": {helper.LABEL: self.descriptor["owner"]}},
            "Mounts": [
                {"Type": "volume", "Name": "test-volume", "Destination": "/var/lib/postgresql"}
            ],
            "State": {"Running": True, "ExitCode": 0, "OOMKilled": False},
        }
        self.volume = {"Name": "test-volume", "Labels": {helper.LABEL: self.descriptor["owner"]}}

    def test_mixed_selector_refuses_before_any_docker_operation(self):
        result = subprocess.run(
            [
                "bash",
                str(ROOT / "tests/site-ledger/postgres.sh"),
                "native_startup::cold_client::native_installed_client_reconciles_after_database_process_restart",
                "other",
            ],
            capture_output=True,
            text=True,
            timeout=5,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("dedicated single-selector", result.stderr)

    def test_unverified_cleanup_cannot_report_success(self):
        source = (ROOT / "tests/site-ledger/postgres.sh").read_text()
        cleanup = source[source.index("cleanup() {") : source.index("trap cleanup EXIT")]
        result = subprocess.run(
            [
                "bash",
                "-c",
                'container=test; restart_owner=test; restart_volume=test; restart_descriptor=""; docker() { return 1; }; '
                + cleanup
                + "\ntrue\ncleanup",
            ],
            capture_output=True,
            text=True,
            timeout=5,
        )
        self.assertEqual(result.returncode, 1)

    def test_null_owner_cannot_authorize_unlabelled_resources(self):
        self.descriptor["owner"] = None
        with patch.object(helper, "inspect") as inspect:
            with self.assertRaises(ValueError):
                helper.restart(self.descriptor)
            inspect.assert_not_called()

    def test_unowned_or_replaced_resource_never_stops(self):
        for target, field, value in [
            ("container", "Id", "b" * 64),
            ("container", "Mounts", []),
            ("container", "Config", {"Labels": {}}),
            ("volume", "Labels", {}),
        ]:
            container, volume = copy.deepcopy(self.container), copy.deepcopy(self.volume)
            (container if target == "container" else volume)[field] = value
            with (
                self.subTest(target=target, field=field),
                patch.object(helper, "inspect", side_effect=[container, volume]),
                patch.object(helper, "docker") as docker,
            ):
                with self.assertRaises(ValueError):
                    helper.restart(self.descriptor)
                docker.assert_not_called()

    def test_owned_restart_requires_observed_stop_then_ready(self):
        states = [
            self.container,
            self.volume,
            {**self.container, "State": {"Running": False, "ExitCode": 0, "OOMKilled": False}},
            self.container,
            self.volume,
        ]
        with (
            patch.object(helper, "inspect", side_effect=states),
            patch.object(
                helper,
                "docker",
                side_effect=["", subprocess.CalledProcessError(1, ["docker", "exec"]), "", ""],
            ) as docker,
        ):
            result = helper.restart(self.descriptor)
        self.assertTrue(result["observed_stopped"])
        self.assertTrue(result["database_unavailable_observed"])
        self.assertEqual(
            docker.call_args_list[0].args[0], ["stop", "--time", "20", self.descriptor["container"]]
        )
        self.assertEqual(docker.call_args_list[2].args[0], ["start", self.descriptor["container"]])

    def test_database_still_available_while_stopped_refuses(self):
        states = [
            self.container,
            self.volume,
            {**self.container, "State": {"Running": False, "ExitCode": 0, "OOMKilled": False}},
            self.container,
            self.volume,
        ]
        with (
            patch.object(helper, "inspect", side_effect=states),
            patch.object(helper, "docker", return_value=""),
        ):
            with self.assertRaises(ValueError):
                helper.restart(self.descriptor)

    def test_forced_stop_is_not_graceful_acceptance(self):
        stopped = {
            **self.container,
            "State": {"Running": False, "ExitCode": 137, "OOMKilled": False},
        }
        with (
            patch.object(
                helper,
                "inspect",
                side_effect=[self.container, self.volume, stopped, self.container, self.volume],
            ),
            patch.object(helper, "docker"),
        ):
            with self.assertRaises(ValueError):
                helper.restart(self.descriptor)

    def test_false_stop_does_not_start(self):
        with (
            patch.object(
                helper, "inspect", side_effect=[self.container, self.volume, self.container]
            ),
            patch.object(helper, "docker") as docker,
        ):
            with self.assertRaises(ValueError):
                helper.restart(self.descriptor)
        self.assertEqual(docker.call_count, 1)


if __name__ == "__main__":
    unittest.main()
