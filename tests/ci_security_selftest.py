#!/usr/bin/env python3
"""Negative controls for secret, license, and scanner-lock policy."""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
LICENSE_SPEC = importlib.util.spec_from_file_location(
    "check_dependency_licenses", ROOT / "scripts/check_dependency_licenses.py"
)
assert LICENSE_SPEC is not None and LICENSE_SPEC.loader is not None
LICENSE_CHECKER = importlib.util.module_from_spec(LICENSE_SPEC)
sys.modules[LICENSE_SPEC.name] = LICENSE_CHECKER
LICENSE_SPEC.loader.exec_module(LICENSE_CHECKER)


class CiSecuritySelfTest(unittest.TestCase):
    def test_hub_fuzz_workspace_mirrors_root_rust_lints(self) -> None:
        root_manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        fuzz_manifest = tomllib.loads(
            (ROOT / "services/hub/fuzz/Cargo.toml").read_text(encoding="utf-8")
        )

        self.assertTrue(fuzz_manifest["lints"]["workspace"])
        self.assertEqual(
            fuzz_manifest["workspace"]["lints"],
            root_manifest["workspace"]["lints"],
        )

    def test_cargo_inventory_covers_nested_manifests_without_duplicates(self) -> None:
        shared = {
            "name": "shared",
            "version": "1.0.0",
            "license": "MIT",
        }
        nested = {
            "name": "nested-only",
            "version": "2.0.0",
            "license": "Apache-2.0",
        }
        metadata = [
            {"packages": [shared]},
            {"packages": [shared, nested]},
        ]

        with mock.patch.object(LICENSE_CHECKER, "run_json", side_effect=metadata) as run:
            inventory = LICENSE_CHECKER.cargo_inventory(ROOT)

        self.assertEqual(
            inventory,
            [
                {
                    "ecosystem": "cargo",
                    "name": "nested-only",
                    "version": "2.0.0",
                    "license": "Apache-2.0",
                },
                {
                    "ecosystem": "cargo",
                    "name": "shared",
                    "version": "1.0.0",
                    "license": "MIT",
                },
            ],
        )
        self.assertEqual(run.call_count, len(LICENSE_CHECKER.CARGO_MANIFESTS))
        for call, manifest in zip(run.call_args_list, LICENSE_CHECKER.CARGO_MANIFESTS):
            self.assertIn(str(manifest), call.args[0])

    def make_repository(self) -> Path:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        subprocess.run(["git", "init", "-q", "-b", "main"], cwd=root, check=True)
        subprocess.run(
            ["git", "config", "user.email", "security-fixture@example.invalid"],
            cwd=root,
            check=True,
        )
        subprocess.run(["git", "config", "user.name", "Security fixture"], cwd=root, check=True)
        return root

    def commit(self, root: Path, message: str) -> str:
        subprocess.run(["git", "add", "-A"], cwd=root, check=True)
        subprocess.run(["git", "commit", "-qm", message], cwd=root, check=True)
        return subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=root,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def run_secret_scan(self, root: Path, base: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                os.environ.get("PYTHON", "python3"),
                str(ROOT / "scripts/check_secrets.py"),
                "--root",
                str(root),
                "--base-ref",
                base,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )

    def run_license_expression(self, expression: str) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            inventory.write_text(
                json.dumps(
                    [
                        {
                            "ecosystem": "fixture",
                            "name": "spdx-expression",
                            "version": "1",
                            "license": expression,
                        }
                    ]
                ),
                encoding="utf-8",
            )
            return subprocess.run(
                [
                    "python3",
                    "scripts/check_dependency_licenses.py",
                    "--inventory-file",
                    str(inventory),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )

    def test_disallowed_license_fails_for_the_intended_reason(self) -> None:
        completed = subprocess.run(
            [
                "python3",
                "scripts/check_dependency_licenses.py",
                "--inventory-file",
                "tests/fixtures/ci/disallowed-license.json",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("denied license token GPL-3.0-only", completed.stderr)

    def test_empty_dependency_inventory_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            inventory.write_text("[]\n", encoding="utf-8")
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/check_dependency_licenses.py",
                    "--inventory-file",
                    str(inventory),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("dependency inventory is empty", completed.stderr)

    def test_spdx_or_accepts_a_selectable_permissive_branch(self) -> None:
        completed = self.run_license_expression("MIT OR Apache-2.0 OR LGPL-2.1-or-later")
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_spdx_and_requires_every_license_obligation(self) -> None:
        completed = self.run_license_expression("MIT AND LGPL-2.1-or-later")
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("denied license token LGPL-2.1-or-later", completed.stderr)

    def test_spdx_parentheses_and_operator_precedence_fail_closed(self) -> None:
        selectable = self.run_license_expression("MIT OR Apache-2.0 AND LGPL-2.1-or-later")
        self.assertEqual(selectable.returncode, 0, selectable.stderr)

        mandatory_denied = self.run_license_expression("(MIT OR Apache-2.0) AND LGPL-2.1-or-later")
        self.assertNotEqual(mandatory_denied.returncode, 0)
        self.assertIn("denied license token LGPL-2.1-or-later", mandatory_denied.stderr)

    def test_malformed_spdx_expressions_fail_closed(self) -> None:
        malformed = ("OR", "WITH", "MIT OR", "MIT??", "(MIT OR)")
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            for expression in malformed:
                with self.subTest(expression=expression):
                    inventory.write_text(
                        json.dumps(
                            [
                                {
                                    "ecosystem": "fixture",
                                    "name": "malformed",
                                    "version": "1",
                                    "license": expression,
                                }
                            ]
                        ),
                        encoding="utf-8",
                    )
                    completed = subprocess.run(
                        [
                            "python3",
                            "scripts/check_dependency_licenses.py",
                            "--inventory-file",
                            str(inventory),
                        ],
                        cwd=ROOT,
                        check=False,
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("invalid SPDX expression", completed.stderr)

    def test_high_confidence_secret_is_redacted_and_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "secret.txt"
            fixture.write_text("token=" + "ghp_" + "A" * 40 + "\n", encoding="utf-8")
            report = Path(temporary) / "report.json"
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/check_secrets.py",
                    "--output",
                    str(report),
                    str(fixture),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("github-token", completed.stderr)
            self.assertNotIn("ghp_", completed.stderr)
            payload = json.loads(report.read_text(encoding="utf-8"))
            self.assertEqual(payload["finding_count"], 1)
            self.assertTrue(payload["findings"][0]["redacted"])

    def test_modern_github_pat_is_redacted_and_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "secret.txt"
            fixture.write_text("github_pat_" + "A" * 82 + "\n", encoding="utf-8")
            completed = subprocess.run(
                ["python3", "scripts/check_secrets.py", str(fixture)],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("github-fine-grained-pat", completed.stderr)
            self.assertNotIn("github_pat_", completed.stderr)

    def test_public_interoperability_key_is_not_misclassified(self) -> None:
        completed = subprocess.run(
            [
                "python3",
                "scripts/check_secrets.py",
                "tests/fixtures/golden_event.public-test-key.json",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_transient_secret_in_intermediate_commit_is_rejected(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("clean\n", encoding="utf-8")
        base = self.commit(root, "base")
        (root / "history.txt").write_text("token=" + "ghp_" + "T" * 40 + "\n", encoding="utf-8")
        self.commit(root, "introduce transient secret")
        (root / "history.txt").write_text("clean again\n", encoding="utf-8")
        self.commit(root, "delete transient secret")

        completed = self.run_secret_scan(root, base)
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("contribution:", completed.stderr)
        self.assertIn("github-token", completed.stderr)
        self.assertNotIn("ghp_", completed.stderr)

    def test_secret_in_commit_message_is_rejected(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("clean\n", encoding="utf-8")
        base = self.commit(root, "base")
        (root / "history.txt").write_text("still clean\n", encoding="utf-8")
        self.commit(root, "message leak " + "ghp_" + "M" * 40)

        completed = self.run_secret_scan(root, base)
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("contribution-message:", completed.stderr)
        self.assertIn("github-token", completed.stderr)
        self.assertNotIn("ghp_", completed.stderr)

    def test_deletion_only_secret_remediation_is_not_blocked(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("token=" + "ghp_" + "R" * 40 + "\n", encoding="utf-8")
        base = self.commit(root, "base with historical secret")
        (root / "history.txt").write_text("redacted\n", encoding="utf-8")
        self.commit(root, "remove historical secret")

        completed = self.run_secret_scan(root, base)
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_osv_assets_are_full_platform_locked(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            lock = tomllib.load(handle)
        scanner = lock["security"]["osv_scanner"]
        self.assertEqual(scanner["version"], "2.3.8")
        self.assertEqual(
            set(scanner["assets"]),
            {"darwin_amd64", "darwin_arm64", "linux_amd64", "linux_arm64"},
        )
        for asset in scanner["assets"].values():
            self.assertRegex(asset["sha256"], r"^[0-9a-f]{64}$")
            self.assertGreater(asset["bytes"], 1_000_000)

    def test_corrupt_cached_osv_binary_fails_before_execution(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            scanner = tomllib.load(handle)["security"]["osv_scanner"]
        platform_key = {
            ("Darwin", "x86_64"): "darwin_amd64",
            ("Darwin", "arm64"): "darwin_arm64",
            ("Linux", "x86_64"): "linux_amd64",
            ("Linux", "aarch64"): "linux_arm64",
            ("Linux", "arm64"): "linux_arm64",
        }[(platform.system(), platform.machine())]
        with tempfile.TemporaryDirectory() as temporary:
            cache = Path(temporary)
            binary = cache / f"v{scanner['version']}" / scanner["assets"][platform_key]["name"]
            binary.parent.mkdir(parents=True)
            binary.write_text("#!/bin/sh\necho should-not-run\n", encoding="utf-8")
            binary.chmod(0o755)
            environment = os.environ.copy()
            environment.update(
                {
                    "ENGRAM_OSV_NO_DOWNLOAD": "1",
                    "ENGRAM_SECURITY_TOOL_CACHE_DIR": str(cache),
                }
            )
            completed = subprocess.run(
                [str(ROOT / "scripts/osv-scanner.sh"), "--print-path"],
                cwd=ROOT,
                env=environment,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("OSV-Scanner size mismatch", completed.stderr)
        self.assertNotIn("should-not-run", completed.stdout + completed.stderr)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CiSecuritySelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
