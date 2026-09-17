#!/usr/bin/env python3
"""Exercise the real CI gate entrypoints on temporary hostile Git branches."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]


class FixtureBranchSelfTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.temporary = tempfile.TemporaryDirectory()
        cls.repository = Path(cls.temporary.name) / "repository"
        shutil.copytree(
            ROOT,
            cls.repository,
            ignore=shutil.ignore_patterns(
                ".git",
                ".cache",
                ".ruff_cache",
                ".venv",
                "__pycache__",
                "*.pyc",
                "node_modules",
                "target",
            ),
        )
        cls.git("init", "-q", "-b", "main")
        cls.git("config", "user.email", "ci-fixture@example.invalid")
        cls.git("config", "user.name", "CI fixture")
        cls.git("add", "-A")
        cls.git("commit", "-q", "-s", "-m", "fixture baseline")
        cls.base = cls.git("rev-parse", "HEAD", capture=True).strip()
        cls.shared_environment = os.environ.copy()
        for variable in (
            "ENGRAM_CI_BASE_REF",
            "DCO_BASE_REF",
            "ENGRAM_PROTO_BASE_REF",
            "ENGRAM_MIGRATION_BASE_REF",
        ):
            cls.shared_environment.pop(variable, None)
        cls.shared_environment.update(
            {
                "ENGRAM_TOOL_CACHE_DIR": os.environ.get(
                    "ENGRAM_TOOL_CACHE_DIR", str(ROOT / ".cache/engram-tools")
                ),
                "ENGRAM_MISE_ROOT": subprocess.run(
                    [str(ROOT / "scripts/mise.sh"), "--print-root"],
                    cwd=ROOT,
                    check=True,
                    capture_output=True,
                    text=True,
                ).stdout.strip(),
                "ENGRAM_MISE_NO_DOWNLOAD": "1",
                "UV_PROJECT_ENVIRONMENT": str(ROOT / ".venv"),
            }
        )

    @classmethod
    def tearDownClass(cls) -> None:
        cls.temporary.cleanup()

    @classmethod
    def git(cls, *arguments: str, capture: bool = False) -> str:
        completed = subprocess.run(
            ["git", *arguments],
            cwd=cls.repository,
            check=True,
            capture_output=capture,
            text=True,
        )
        return completed.stdout if capture else ""

    def branch(self, name: str) -> Path:
        destination = Path(self.temporary.name) / name
        self.git("worktree", "add", "-q", "-b", name, str(destination), self.base)
        subprocess.run(
            [str(destination / "scripts/mise.sh"), "trust", "--yes", destination / "mise.toml"],
            cwd=destination,
            env=self.shared_environment,
            check=True,
            capture_output=True,
            text=True,
        )
        return destination

    def commit(self, worktree: Path, message: str) -> None:
        subprocess.run(["git", "add", "-A"], cwd=worktree, check=True)
        subprocess.run(["git", "commit", "-q", "-s", "-m", message], cwd=worktree, check=True)

    def assert_gate_rejects(
        self,
        worktree: Path,
        command: list[str],
        marker: str,
        extra_environment: dict[str, str] | None = None,
    ) -> None:
        environment = self.shared_environment.copy()
        environment.update(extra_environment or {})
        completed = subprocess.run(
            command,
            cwd=worktree,
            env=environment,
            check=False,
            capture_output=True,
            text=True,
            timeout=180,
        )
        diagnostic = completed.stdout + completed.stderr
        self.assertNotEqual(completed.returncode, 0, "hostile fixture branch passed its gate")
        self.assertIn(marker, diagnostic)

    def test_broken_format_branch_reaches_real_format_gate(self) -> None:
        worktree = self.branch("ci-fixture-broken-format")
        target = worktree / "tests/conformance/rust/tests/golden_event_unit.rs"
        target.write_text(
            target.read_text(encoding="utf-8")
            + "\n"
            + (worktree / "tests/fixtures/ci/broken_format.rs.txt").read_text(encoding="utf-8"),
            encoding="utf-8",
        )
        self.commit(worktree, "add broken format fixture")
        self.assert_gate_rejects(
            worktree,
            ["./scripts/mise.sh", "exec", "--", "just", "ci-format-check"],
            "deliberately_broken_format",
        )

    def test_broken_proto_branch_reaches_real_proto_gate(self) -> None:
        worktree = self.branch("ci-fixture-broken-proto")
        destination = worktree / "proto/bad/v1/bad.proto"
        destination.parent.mkdir(parents=True)
        shutil.copy2(worktree / "tests/fixtures/proto/lint/bad/v1/bad.proto", destination)
        self.commit(worktree, "add broken proto fixture")
        self.assert_gate_rejects(
            worktree,
            ["./scripts/mise.sh", "exec", "--", "just", "proto-check"],
            'Field name "BadField"',
            {"ENGRAM_PROTO_BASE_REF": self.base},
        )

    def test_disallowed_license_branch_reaches_real_policy_gate(self) -> None:
        worktree = self.branch("ci-fixture-disallowed-license")
        path = worktree / "tests/conformance/cpp/dependencies.lock.json"
        payload = json.loads(path.read_text(encoding="utf-8"))
        payload["archives"][0]["license"] = "GPL-3.0-only"
        path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
        self.commit(worktree, "add disallowed license fixture")
        self.assert_gate_rejects(
            worktree,
            ["./scripts/mise.sh", "exec", "--", "./scripts/ci_security.sh", "policy"],
            "denied license token GPL-3.0-only",
            {"ENGRAM_CI_BASE_REF": self.base},
        )

    def test_broken_test_branch_reaches_real_language_gate(self) -> None:
        worktree = self.branch("ci-fixture-broken-test")
        path = worktree / "tests/conformance/python/test_golden_event_unit.py"
        text = path.read_text(encoding="utf-8").replace(
            "self.assertEqual(message.source_sequence, 9_007_199_254_740_993)",
            "self.assertEqual(message.source_sequence, 1)",
            1,
        )
        path.write_text(text, encoding="utf-8")
        self.commit(worktree, "add broken unit test fixture")
        self.assert_gate_rejects(
            worktree,
            [
                "./scripts/mise.sh",
                "exec",
                "--",
                "./scripts/ci_language_tests.sh",
                "python",
                "local",
            ],
            "FAIL: test_generated_binding_preserves_optional_zero_and_uint64",
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(FixtureBranchSelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
